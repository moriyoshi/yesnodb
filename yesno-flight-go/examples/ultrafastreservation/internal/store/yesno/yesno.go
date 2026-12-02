// Package yesno implements store.Store on yesnodb over Arrow Flight.
//
// yesnodb stores sets of u64 ordinals under u64 keys. Every decision point in
// this backend is a test-and-set decided under the shard's write lock:
//
//   - claiming a seat        TAKEN(event, section) ∌ seat → insert it
//   - resolving a hold       RESOLVED(event, seq%64) ∌ seq → insert it
//     (confirm, release and expiry race on the same bit; exactly one wins)
//   - leasing hold-id blocks InsertOne(IDBLOCK(event), block)
//
// Two modes, chosen at Open (Options.Mode, UFR_YESNO_MODE):
//
//   - conditional (default when the server advertises
//     FeatureConditionalApply, yesno >= d1cecdb): each operation is one
//     all-or-nothing Apply. A hold is InsertIfAbsent on every seat plus the
//     HOLD record; best-available is TakeFirstAbsentInto(TAKEN → HOLD), the
//     server picking the n lowest free seats; confirm and release are
//     InsertIfAbsent(RESOLVED) plus SOLD, or the TAKEN removals. A failed
//     condition applies nothing, so there is no saga and nothing to orphan.
//   - saga (older servers): InsertOne per seat, compensating on a loss, then a
//     second commit to publish the HOLD record or the confirm/free rows.
//
// All state is durable in yesnod; reservd keeps only a sweeper cursor and an
// id block in memory.
//
// Key layout: kind:8 | event:24 | sub:32.
//
//	TAKEN(e, section)  seats held or sold        (per section → spreads shards)
//	SOLD(e, section)   seats confirmed
//	HOLD(e, seq)       the hold's seats, plus one expiry tag ordinal
//	RESOLVED(e, seq%64) seq of every resolved hold (the arbiter)
//	CONFIRMED(e, seq%64) seq of every confirmed hold (audit)
//	EXP(e, second)     hold ids of event e expiring in that unix second
//	IDBLOCK(e)         leased 65,536-id blocks
//
// Every key of an event agrees on bits 32..55, so a database created with
// db.shard_key_mask = "0x00ffffff00000000" commits each operation on one shard.
//
// Known limitations:
//   - saga mode only: a losing multi-seat request briefly owns some seats
//     before compensating, so a concurrent request may see them as taken; a
//     crash between claiming seats and publishing the HOLD record (or between
//     winning RESOLVED and publishing SOLD) leaves seats orphaned;
//   - expiry has one-second granularity (ExpiresAt is rounded up).
//
// The hold token carries the hold's seats and expiry second, authenticated
// with an HMAC (see sealHold), so Confirm and Release go straight to the
// RESOLVED arbiter without reading the HOLD record back. A token this process
// cannot verify (another process's key, or none) falls back to the read.
package yesno

import (
	"context"
	"crypto/hmac"
	crand "crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/binary"
	"errors"
	"fmt"
	"math/bits"
	"math/rand/v2"
	"os"
	"slices"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/apache/arrow-go/v18/arrow"
	"github.com/apache/arrow-go/v18/arrow/array"
	yn "github.com/moriyoshi/yesnodb/yesno-flight-go"
	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

const (
	kTaken     = 1
	kSold      = 2
	kHold      = 3
	kResolved  = 4
	kConfirmed = 5
	kExp       = 6
	kIDBlock   = 7

	resolvedFanout = 64
	expiryTag      = uint64(1) << 40 // HOLD ordinals >= this encode the expiry second
	blockBits      = 16
)

func key(kind uint64, ev catalog.EventID, sub uint32) uint64 {
	return kind<<56 | uint64(ev)<<32 | uint64(sub)
}
func takenKey(ev catalog.EventID, sec catalog.SectionID) uint64 { return key(kTaken, ev, uint32(sec)) }
func soldKey(ev catalog.EventID, sec catalog.SectionID) uint64  { return key(kSold, ev, uint32(sec)) }
func holdKey(id uint64) uint64                                  { return kHold<<56 | id }
func resolvedKey(ev catalog.EventID, seq uint32) uint64 {
	return key(kResolved, ev, seq%resolvedFanout)
}
func confirmedKey(ev catalog.EventID, seq uint32) uint64 {
	return key(kConfirmed, ev, seq%resolvedFanout)
}
func expKey(ev catalog.EventID, sec int64) uint64 { return key(kExp, ev, uint32(sec)) }

// holdID packs event and sequence; it is also the HoldRef.ID.
func holdID(ev catalog.EventID, seq uint32) uint64 { return uint64(ev)<<32 | uint64(seq) }
func splitHold(id uint64) (catalog.EventID, uint32) {
	return catalog.EventID(id >> 32 & catalog.MaxEventID), uint32(id)
}

// Options tunes the backend.
type Options struct {
	// Conns is the number of gRPC connections; calls are spread round-robin.
	Conns int
	// SweepLookback bounds how far behind the sweeper rescans expiry buckets
	// to pick up holds published late.
	SweepLookback time.Duration
	// TokenKey authenticates the seat list carried in hold tokens. Processes
	// sharing a key accept each other's tokens; with none, a random key is
	// used and foreign tokens fall back to reading the HOLD record.
	TokenKey []byte
	// Mode picks how multi-seat decisions are made: "conditional" (one
	// all-or-nothing Apply per operation; needs FeatureConditionalApply),
	// "saga" (InsertOne per seat, compensate on loss), or "" to use
	// conditional when the server supports it. UFR_YESNO_MODE overrides "".
	Mode string
}

// Store is the yesnodb backend.
type Store struct {
	clients []*yn.Client
	rr      atomic.Uint64
	cat     *catalog.Catalog
	addr    string
	opts    Options
	retries atomic.Uint64
	now     store.Clock

	cond bool // conditional Apply (yesno >= d1cecdb) instead of the saga

	allocMu sync.Mutex
	alloc   map[catalog.EventID]*idBlock

	sweepMu     sync.Mutex
	sweepCursor int64 // next unswept second
}

type idBlock struct {
	next, end uint32
	hint      uint32
}

// Open dials yesnod at addr (host:port, plaintext).
func Open(addr string, opts Options, cat *catalog.Catalog) (*Store, error) {
	if opts.Conns <= 0 {
		opts.Conns = 8
	}
	if opts.SweepLookback <= 0 {
		opts.SweepLookback = 10 * time.Second
	}
	if len(opts.TokenKey) == 0 {
		opts.TokenKey = make([]byte, 32)
		crand.Read(opts.TokenKey)
	}
	s := &Store{cat: cat, addr: addr, opts: opts, now: time.Now, alloc: map[catalog.EventID]*idBlock{}}
	for i := 0; i < opts.Conns; i++ {
		c, err := yn.Dial(addr, yn.WithInsecureTransport(), yn.WithGRPCDialOptions(
			grpc.WithDefaultCallOptions(grpc.MaxCallRecvMsgSize(64<<20)),
		))
		if err != nil {
			s.Close()
			return nil, err
		}
		s.clients = append(s.clients, c)
	}
	supports, err := s.c().Supports(context.Background(), yn.FeatureConditionalApply)
	if err != nil {
		s.Close()
		return nil, fmt.Errorf("yesnod at %s: %w", addr, err)
	}
	if opts.Mode == "" {
		opts.Mode = os.Getenv("UFR_YESNO_MODE")
	}
	switch opts.Mode {
	case "", "auto":
		s.cond = supports
	case "conditional":
		if !supports {
			s.Close()
			return nil, fmt.Errorf("yesnod at %s does not support conditional Apply", addr)
		}
		s.cond = true
	case "saga":
	default:
		s.Close()
		return nil, fmt.Errorf("yesno: unknown mode %q", opts.Mode)
	}
	s.sweepCursor = s.now().Unix()
	return s, nil
}

func (s *Store) c() *yn.Client { return s.clients[s.rr.Add(1)%uint64(len(s.clients))] }

func (s *Store) Name() string    { return "yesno" }
func (s *Store) Retries() uint64 { return s.retries.Load() }
func (s *Store) Info() map[string]string {
	info := map[string]string{
		"backend": "yesno", "addr": s.addr, "grpc_conns": fmt.Sprint(s.opts.Conns),
		"durability": "fsync per commit (group commit)",
		"mode":       map[bool]string{true: "conditional", false: "saga"}[s.cond],
	}
	if st, err := s.c().Stats(context.Background()); err == nil {
		info["server_stats"] = fmt.Sprintf("%+v", st)
	}
	return info
}
func (s *Store) Close() error {
	var err error
	for _, c := range s.clients {
		err = errors.Join(err, c.Close())
	}
	return err
}

// SetClock replaces the time source (tests).
func (s *Store) SetClock(c store.Clock) { s.now = c }

// retryable: the server refused the commit before applying anything, so a
// retry cannot double-apply. Ambiguous transport failures are NOT retried —
// a lost InsertOne reply would make our own claim look like someone else's.
func retryable(err error) bool {
	st, ok := status.FromError(err)
	if !ok {
		return false
	}
	switch st.Code() {
	case codes.ResourceExhausted: // commit ring / reader registry full (yesno >= 547a0b2)
		return true
	case codes.Internal: // the same conditions on older servers
		return strings.Contains(st.Message(), "commit ring is full") || strings.Contains(st.Message(), "snapshot registry is full")
	}
	return false
}

// readRetryable additionally covers snapshot races, which are safe for reads.
func readRetryable(err error) bool {
	if retryable(err) {
		return true
	}
	st, ok := status.FromError(err)
	return ok && (st.Code() == codes.Aborted || st.Code() == codes.Unavailable)
}

// Mutations are detached from the caller's cancellation. A gRPC call
// cancelled client-side may still be applied by the server, and an InsertOne
// whose answer we never read is a claim nobody owns: its seat would stay
// taken forever, and no one may safely remove it. So once a mutation is sent
// it runs to completion (bounded by mutationTimeout); request deadlines are
// honoured only *between* steps, where the saga can still compensate.
const mutationTimeout = 2 * time.Minute

func detach(ctx context.Context) (context.Context, context.CancelFunc) {
	return context.WithTimeout(context.WithoutCancel(ctx), mutationTimeout)
}

func (s *Store) insertOne(ctx context.Context, k, ord uint64) (bool, error) {
	ctx, cancel := detach(ctx)
	defer cancel()
	var won bool
	err := store.Retry(ctx, retryable, &s.retries, func() error {
		var err error
		won, err = s.c().InsertOne(ctx, k, ord)
		return err
	})
	return won, err
}

func (s *Store) apply(ctx context.Context, m []yn.Mutation) (uint64, error) {
	ctx, cancel := detach(ctx)
	defer cancel()
	var ack yn.Ack
	err := store.Retry(ctx, retryable, &s.retries, func() error {
		var err error
		ack, err = s.c().Apply(ctx, m)
		return err
	})
	return ack.Version, err
}

var errPrecondition = errors.New("yesno: precondition failed")

// condApply sends an all-or-nothing batch with conditional rows. A failed
// condition comes back as errPrecondition, and then nothing was applied on
// any shard. Refusals before applying (ring full) are retried as for apply.
func (s *Store) condApply(ctx context.Context, m []yn.Mutation) (yn.Ack, error) {
	ctx, cancel := detach(ctx)
	defer cancel()
	var ack yn.Ack
	err := store.Retry(ctx, retryable, &s.retries, func() error {
		var err error
		ack, err = s.c().Apply(ctx, m)
		return err
	})
	if _, ok := errors.AsType[*yn.PreconditionError](err); ok {
		return ack, errPrecondition
	}
	return ack, err
}

// Reads go straight to DoGet with a hand-built ticket at version 0
// ("whatever is current"), skipping GetFlightInfo: one round trip instead of
// two, and no ticket lease. (Before yesno 547a0b2, GetFlightInfo leases could
// fill db.max_readers under write-heavy load and wedge every read until
// restart; this path also avoids that on older servers.) A version-0 ticket
// registers a reader only for the duration of the read itself.

const chunkBits = 16

func (s *Store) fetch(ctx context.Context, e yn.Expr, wire yn.SetWire, lo, hi uint64, each func(arrow.RecordBatch) error) error {
	return store.Retry(ctx, readRetryable, &s.retries, func() error {
		tk := yn.Ticket{PrefixLo: lo >> chunkBits, PrefixHi: (hi + 1<<chunkBits - 1) >> chunkBits, Wire: wire, Expression: e}
		if k, ok := e.(yn.KeyExpr); ok {
			// A bare key is served from the header's key field, as the
			// tickets yesnod mints for one do.
			tk.Key = k.Key
		}
		if tk.PrefixHi <= tk.PrefixLo {
			tk.PrefixHi = tk.PrefixLo + 1
		}
		b, err := tk.Encode()
		if err != nil {
			return err
		}
		r, err := s.c().FetchTicket(ctx, b)
		if err != nil {
			return err
		}
		defer r.Release()
		for r.Next() {
			if err := each(r.RecordBatch()); err != nil {
				return err
			}
		}
		return r.Err()
	})
}

// query returns the ordinals of e that lie in [lo, hi).
func (s *Store) query(ctx context.Context, e yn.Expr, lo, hi uint64) ([]uint64, error) {
	var out []uint64
	err := s.fetch(ctx, e, yn.SetWireOrdinals, lo, hi, func(rec arrow.RecordBatch) error {
		col, ok := rec.Column(0).(*array.Uint64)
		if !ok {
			return fmt.Errorf("yesno: unexpected ordinal column %T", rec.Column(0))
		}
		out = append(out, col.Uint64Values()...)
		return nil
	})
	if err != nil {
		return nil, err
	}
	// The prefix window is chunk-granular; trim to [lo, hi).
	i, _ := slices.BinarySearch(out, lo)
	j, _ := slices.BinarySearch(out, hi)
	return out[i:j], nil
}

// queryAll returns every ordinal of e.
func (s *Store) queryAll(ctx context.Context, e yn.Expr) ([]uint64, error) {
	return s.query(ctx, e, 0, 1<<48-1)
}

// bits returns e materialized as an LSB-first bitvector over [0, hi).
func (s *Store) fetchBits(ctx context.Context, e yn.Expr, hi uint64) ([]byte, error) {
	var out []byte
	err := s.fetch(ctx, e, yn.SetWireBitvector, 0, hi, func(rec arrow.RecordBatch) error {
		col, ok := rec.Column(0).(*array.Binary)
		if !ok {
			return fmt.Errorf("yesno: unexpected bitvector column %T", rec.Column(0))
		}
		for i := 0; i < col.Len(); i++ {
			out = append(out, col.Value(i)...)
		}
		return nil
	})
	return out, err
}

// popcount counts set bits in [lo, hi) of an LSB-first bitvector.
func popcount(b []byte, lo, hi uint64) int {
	n := 0
	for i := lo; i < hi; {
		if i%64 == 0 && i+64 <= hi && int(i/8)+8 <= len(b) {
			n += bits.OnesCount64(binary.LittleEndian.Uint64(b[i/8:]))
			i += 64
			continue
		}
		if int(i/8) < len(b) && b[i/8]&(1<<(i%8)) != 0 {
			n++
		}
		i++
	}
	return n
}

// Reset deletes every key in the database.
func (s *Store) Reset(ctx context.Context) error {
	keys, err := s.c().Keys(ctx)
	if err != nil {
		return err
	}
	for len(keys) > 0 {
		n := min(len(keys), 4096)
		m := make([]yn.Mutation, n)
		for i, k := range keys[:n] {
			m[i] = yn.DeleteKey(k)
		}
		if _, err := s.apply(ctx, m); err != nil {
			return err
		}
		keys = keys[n:]
	}
	s.allocMu.Lock()
	s.alloc = map[catalog.EventID]*idBlock{}
	s.allocMu.Unlock()
	s.sweepMu.Lock()
	s.sweepCursor = s.now().Unix()
	s.sweepMu.Unlock()
	return nil
}

// nextSeq hands out a hold sequence number, leasing a fresh block of 2^16 ids
// with InsertOne when the current one runs out. Leases are durable, so ids
// never repeat across processes or restarts (until Reset).
func (s *Store) nextSeq(ctx context.Context, ev catalog.EventID) (uint32, error) {
	s.allocMu.Lock()
	defer s.allocMu.Unlock()
	b := s.alloc[ev]
	if b == nil {
		b = &idBlock{hint: rand.Uint32N(1 << 8)}
		s.alloc[ev] = b
	}
	if b.next == b.end {
		for blk := b.hint; ; blk++ {
			if blk >= 1<<(32-blockBits) {
				return 0, errors.New("yesno: hold id space exhausted")
			}
			won, err := s.insertOne(ctx, key(kIDBlock, ev, 0), uint64(blk))
			if err != nil {
				return 0, err
			}
			if won {
				b.next, b.end, b.hint = blk<<blockBits, (blk+1)<<blockBits, blk+1
				if b.next == 0 {
					b.next = 1 // keep seq 0 unused
				}
				break
			}
		}
	}
	seq := b.next
	b.next++
	return seq, nil
}

// claim test-and-sets seats in parallel and returns which ones it won.
func (s *Store) claim(ctx context.Context, ev *catalog.Event, seats []catalog.SeatIdx) ([]bool, error) {
	won := make([]bool, len(seats))
	errs := make([]error, len(seats))
	if len(seats) == 1 {
		sec := ev.SectionOf(seats[0])
		won[0], errs[0] = s.insertOne(ctx, takenKey(ev.ID, sec.ID), uint64(seats[0]))
		return won, errs[0]
	}
	var wg sync.WaitGroup
	for i, seat := range seats {
		wg.Add(1)
		go func(i int, seat catalog.SeatIdx) {
			defer wg.Done()
			sec := ev.SectionOf(seat)
			won[i], errs[i] = s.insertOne(ctx, takenKey(ev.ID, sec.ID), uint64(seat))
		}(i, seat)
	}
	wg.Wait()
	return won, errors.Join(errs...)
}

// unclaim compensates: removes seats this request won. Only the winner of a
// seat ever removes it, so this cannot free someone else's seat.
func (s *Store) unclaim(ev *catalog.Event, seats []catalog.SeatIdx) error {
	if len(seats) == 0 {
		return nil
	}
	ctx := context.Background() // compensation runs even if the request was cancelled
	m := make([]yn.Mutation, len(seats))
	for i, seat := range seats {
		m[i] = yn.Remove(takenKey(ev.ID, ev.SectionOf(seat).ID), uint64(seat))
	}
	_, err := s.apply(ctx, m)
	return err
}

// newHold allocates a hold id and its expiry second (rounded up).
func (s *Store) newHold(ctx context.Context, ev catalog.EventID, ttl time.Duration) (uint64, int64, error) {
	seq, err := s.nextSeq(ctx, ev)
	if err != nil {
		return 0, 0, err
	}
	expMs := s.now().Add(ttl).UnixMilli()
	return holdID(ev, seq), (expMs + 999) / 1000, nil
}

// recordRows are the HOLD record's expiry tag and the expiry index entry; the
// HOLD record's seat rows come from the caller (or from a take's also key).
func recordRows(ev catalog.EventID, id uint64, expSec int64) []yn.Mutation {
	return []yn.Mutation{yn.Insert(holdKey(id), expiryTag|uint64(expSec)), yn.Insert(expKey(ev, expSec), id)}
}

func (s *Store) held(ev catalog.EventID, id, ver uint64, expSec int64, seats []catalog.SeatIdx) store.Hold {
	ref := store.HoldRef{ID: id, Version: ver, Data: s.sealHold(id, expSec, seats)}
	return store.Hold{Ref: ref, Event: ev, Seats: seats, ExpiresAt: time.Unix(expSec, 0)}
}

// publish writes the HOLD record and expiry index entry in one commit.
func (s *Store) publish(ctx context.Context, ev *catalog.Event, seats []catalog.SeatIdx, ttl time.Duration) (store.Hold, error) {
	id, expSec, err := s.newHold(ctx, ev.ID, ttl)
	if err != nil {
		return store.Hold{}, err
	}
	m := make([]yn.Mutation, 0, len(seats)+2)
	for _, seat := range seats {
		m = append(m, yn.Insert(holdKey(id), uint64(seat)))
	}
	ver, err := s.apply(ctx, append(m, recordRows(ev.ID, id, expSec)...))
	if err != nil {
		return store.Hold{Ref: store.HoldRef{ID: id}}, err
	}
	return s.held(ev.ID, id, ver, expSec, seats), nil
}

// holdSeatsCond claims the seats and publishes the hold in one conditional
// commit: either every seat was free and the hold exists, or nothing changed.
func (s *Store) holdSeatsCond(ctx context.Context, ev *catalog.Event, seats []catalog.SeatIdx, ttl time.Duration) (store.Hold, error) {
	id, expSec, err := s.newHold(ctx, ev.ID, ttl)
	if err != nil {
		return store.Hold{}, err
	}
	m := make([]yn.Mutation, 0, 2*len(seats)+2)
	for _, seat := range seats {
		m = append(m, yn.InsertIfAbsent(takenKey(ev.ID, ev.SectionOf(seat).ID), uint64(seat)))
	}
	for _, seat := range seats {
		m = append(m, yn.Insert(holdKey(id), uint64(seat)))
	}
	ack, err := s.condApply(ctx, append(m, recordRows(ev.ID, id, expSec)...))
	if errors.Is(err, errPrecondition) {
		return store.Hold{}, store.ErrSeatTaken
	}
	if err != nil {
		return store.Hold{}, err
	}
	return s.held(ev.ID, id, ack.Version, expSec, seats), nil
}

// holdBestCond takes the section's n lowest free seats into TAKEN and the
// HOLD record in one conditional commit; the server picks them under the
// shard lock, so racers never converge on the same seats.
func (s *Store) holdBestCond(ctx context.Context, ev *catalog.Event, sec *catalog.Section, n int, ttl time.Duration) (store.Hold, error) {
	id, expSec, err := s.newHold(ctx, ev.ID, ttl)
	if err != nil {
		return store.Hold{}, err
	}
	m := append([]yn.Mutation{
		yn.TakeFirstAbsentInto(takenKey(ev.ID, sec.ID), uint64(sec.Lo), uint64(sec.Hi)-1, uint32(n), holdKey(id)),
	}, recordRows(ev.ID, id, expSec)...)
	ack, err := s.condApply(ctx, m)
	if errors.Is(err, errPrecondition) {
		return store.Hold{}, store.ErrSoldOut
	}
	if err != nil {
		return store.Hold{}, err
	}
	took := ack.Taken[0]
	if len(took) != n {
		// Cannot happen per the protocol; the hold exists, so let it expire.
		return store.Hold{}, fmt.Errorf("yesno: take returned %d seats, want %d", len(took), n)
	}
	seats := make([]catalog.SeatIdx, n)
	for i, o := range took {
		seats[i] = catalog.SeatIdx(o)
	}
	return s.held(ev.ID, id, ack.Version, expSec, seats), nil
}

func (s *Store) HoldSeats(ctx context.Context, evID catalog.EventID, seats []catalog.SeatIdx, ttl time.Duration) (store.Hold, error) {
	ev := s.cat.Event(evID)
	seats, err := store.ValidateSeats(ev, seats)
	if err != nil {
		return store.Hold{}, err
	}
	if s.cond {
		return s.holdSeatsCond(ctx, ev, seats, ttl)
	}
	won, err := s.claim(ctx, ev, seats)
	var mine []catalog.SeatIdx
	for i, w := range won {
		if w {
			mine = append(mine, seats[i])
		}
	}
	if err != nil || len(mine) != len(seats) {
		if uerr := s.unclaim(ev, mine); uerr != nil {
			err = errors.Join(err, uerr)
		}
		if err != nil {
			return store.Hold{}, err
		}
		return store.Hold{}, store.ErrSeatTaken
	}
	h, err := s.publish(ctx, ev, seats, ttl)
	if err != nil {
		return store.Hold{}, s.abandonPublish(ev, h, seats, err)
	}
	return h, nil
}

// abandonPublish handles a failed publish. If the HOLD record did land, the
// seats belong to that hold and the sweeper will release them at expiry;
// removing them here would let the sweeper later free seats someone else has
// claimed in the meantime. Only if it provably did not land are they undone.
func (s *Store) abandonPublish(ev *catalog.Event, h store.Hold, seats []catalog.SeatIdx, cause error) error {
	if h.Ref.ID != 0 {
		ctx, cancel := detach(context.Background())
		defer cancel()
		ords, err := s.queryAll(ctx, yn.Key(holdKey(h.Ref.ID)))
		if err != nil {
			return errors.Join(cause, err) // unknown: leave the seats claimed rather than risk a double sale
		}
		if len(ords) > 0 {
			return cause
		}
	}
	return errors.Join(cause, s.unclaim(ev, seats))
}

func (s *Store) HoldBest(ctx context.Context, evID catalog.EventID, secID catalog.SectionID, n int, ttl time.Duration) (store.Hold, error) {
	ev := s.cat.Event(evID)
	if ev == nil || ev.Section(secID) == nil {
		return store.Hold{}, store.ErrNotFound
	}
	if n < 1 || n > 16 {
		return store.Hold{}, fmt.Errorf("%w: need 1..16 seats", store.ErrInvalid)
	}
	sec := ev.Section(secID)
	if s.cond {
		return s.holdBestCond(ctx, ev, sec, n, ttl)
	}
	tk := takenKey(evID, secID)
	var mine []catalog.SeatIdx
	fail := func(err error) (store.Hold, error) {
		return store.Hold{}, errors.Join(err, s.unclaim(ev, mine))
	}
	// Uncontended, walk the section front to back in small windows: the
	// result is exactly the n best free seats. After the first lost claim we
	// know racers are converging on the same seats (SQL backends sidestep this
	// with SKIP LOCKED), so switch to the whole section's free list from a
	// random offset, which spreads racers apart.
	cursor := uint64(sec.Lo)
	window := uint64(max(64, n*16))
	contended := false
	spreads := 0
	for len(mine) < n {
		if err := ctx.Err(); err != nil {
			return fail(err)
		}
		var free []uint64
		var err error
		if !contended {
			if cursor >= uint64(sec.Hi) {
				return fail(store.ErrSoldOut)
			}
			hi := min(cursor+window, uint64(sec.Hi))
			free, err = s.query(ctx, yn.AndNot(yn.Range(cursor, hi), yn.Key(tk)), cursor, hi)
			cursor = hi
		} else {
			if spreads++; spreads > 4 {
				return fail(store.ErrSoldOut)
			}
			free, err = s.query(ctx, yn.AndNot(yn.Range(uint64(sec.Lo), uint64(sec.Hi)), yn.Key(tk)), uint64(sec.Lo), uint64(sec.Hi))
			if err == nil && len(free) == 0 {
				return fail(store.ErrSoldOut)
			}
			if len(free) > n {
				off := rand.IntN(len(free))
				free = append(free[off:], free[:off]...)
			}
		}
		if err != nil {
			return fail(err)
		}
		for len(free) > 0 && len(mine) < n {
			if err := ctx.Err(); err != nil {
				return fail(err)
			}
			k := min(n-len(mine), len(free))
			cand := make([]catalog.SeatIdx, k)
			for i := range cand {
				cand[i] = catalog.SeatIdx(free[i])
			}
			free = free[k:]
			won, err := s.claim(ctx, ev, cand)
			for i, w := range won {
				if w {
					mine = append(mine, cand[i])
				} else {
					contended = true
				}
			}
			if err != nil {
				return fail(err)
			}
		}
	}
	slices.Sort(mine)
	h, err := s.publish(ctx, ev, mine, ttl)
	if err != nil {
		return store.Hold{}, s.abandonPublish(ev, h, mine, err)
	}
	return h, nil
}

// sealHold encodes a hold's expiry second and seats for its token:
// uvarint(expSec) uvarint(first seat) uvarint(gap)... followed by a 16-byte
// HMAC-SHA256 over the hold id and that payload.
func (s *Store) sealHold(id uint64, expSec int64, seats []catalog.SeatIdx) string {
	b := binary.AppendUvarint(nil, uint64(expSec))
	prev := uint64(0)
	for i, seat := range seats {
		if i == 0 {
			b = binary.AppendUvarint(b, uint64(seat))
		} else {
			b = binary.AppendUvarint(b, uint64(seat)-prev)
		}
		prev = uint64(seat)
	}
	b = append(b, s.tokenMAC(id, b)...)
	return base64.RawURLEncoding.EncodeToString(b)
}

const tokenMACLen = 16

func (s *Store) tokenMAC(id uint64, payload []byte) []byte {
	m := hmac.New(sha256.New, s.opts.TokenKey)
	m.Write(binary.LittleEndian.AppendUint64(nil, id))
	m.Write(payload)
	return m.Sum(nil)[:tokenMACLen]
}

// openHold returns the hold record sealed in ref.Data, or ok=false when there
// is none or it does not verify.
func (s *Store) openHold(ref store.HoldRef) (holdRecord, bool) {
	evID, seq := splitHold(ref.ID)
	ev := s.cat.Event(evID)
	if ref.Data == "" || ev == nil || seq == 0 {
		return holdRecord{}, false
	}
	b, err := base64.RawURLEncoding.DecodeString(ref.Data)
	if err != nil || len(b) <= tokenMACLen {
		return holdRecord{}, false
	}
	payload, mac := b[:len(b)-tokenMACLen], b[len(b)-tokenMACLen:]
	if !hmac.Equal(mac, s.tokenMAC(ref.ID, payload)) {
		return holdRecord{}, false
	}
	r := holdRecord{ev: ev, seq: seq}
	exp, n := binary.Uvarint(payload)
	if n <= 0 {
		return holdRecord{}, false
	}
	r.expSec = int64(exp)
	payload = payload[n:]
	prev := uint64(0)
	for len(payload) > 0 {
		v, n := binary.Uvarint(payload)
		if n <= 0 {
			return holdRecord{}, false
		}
		if len(r.seats) > 0 {
			v += prev
		}
		r.seats = append(r.seats, catalog.SeatIdx(v))
		prev = v
		payload = payload[n:]
	}
	if len(r.seats) == 0 {
		return holdRecord{}, false
	}
	return r, true
}

// lookupHold uses the token's sealed record when it verifies, and otherwise
// reads the HOLD record.
func (s *Store) lookupHold(ctx context.Context, ref store.HoldRef) (holdRecord, error) {
	if r, ok := s.openHold(ref); ok {
		return r, nil
	}
	return s.readHold(ctx, ref)
}

type holdRecord struct {
	ev     *catalog.Event
	seq    uint32
	seats  []catalog.SeatIdx
	expSec int64
}

// readHold loads a HOLD record.
func (s *Store) readHold(ctx context.Context, ref store.HoldRef) (holdRecord, error) {
	evID, seq := splitHold(ref.ID)
	ev := s.cat.Event(evID)
	if ev == nil || seq == 0 {
		return holdRecord{}, store.ErrNotFound
	}
	var ords []uint64
	var err error
	for attempt := 0; ; attempt++ {
		ords, err = s.queryAll(ctx, yn.Key(holdKey(ref.ID)))
		if err != nil {
			return holdRecord{}, err
		}
		// Reads are not linearizable: a hold published a moment ago may not
		// be visible yet. A HOLD record never disappears, so empty means
		// "not yet" for a while, then "does not exist".
		if len(ords) > 0 || attempt >= 50 {
			break
		}
		time.Sleep(time.Duration(attempt+1) * 200 * time.Microsecond)
	}
	if len(ords) == 0 {
		return holdRecord{}, store.ErrNotFound
	}
	r := holdRecord{ev: ev, seq: seq}
	for _, o := range ords {
		if o >= expiryTag {
			r.expSec = int64(o &^ expiryTag)
		} else {
			r.seats = append(r.seats, catalog.SeatIdx(o))
		}
	}
	return r, nil
}

func (s *Store) Confirm(ctx context.Context, ref store.HoldRef) error {
	r, err := s.lookupHold(ctx, ref)
	if err != nil {
		if errors.Is(err, store.ErrNotFound) {
			return store.ErrHoldExpired
		}
		return err
	}
	if s.now().UnixMilli() >= r.expSec*1000 {
		return store.ErrHoldExpired
	}
	m := make([]yn.Mutation, 0, len(r.seats)+2)
	for _, seat := range r.seats {
		m = append(m, yn.Insert(soldKey(r.ev.ID, r.ev.SectionOf(seat).ID), uint64(seat)))
	}
	m = append(m, yn.Insert(confirmedKey(r.ev.ID, r.seq), uint64(r.seq)), yn.Remove(expKey(r.ev.ID, r.expSec), ref.ID))
	won, err := s.resolve(ctx, r, m)
	if err == nil && !won {
		return store.ErrHoldExpired
	}
	return err
}

// resolve wins the hold's RESOLVED bit and applies then: in the same commit
// in conditional mode, or in a second one after winning InsertOne in saga
// mode. won is false when confirm, release or expiry resolved it first.
func (s *Store) resolve(ctx context.Context, r holdRecord, then []yn.Mutation) (bool, error) {
	arb := yn.InsertIfAbsent(resolvedKey(r.ev.ID, r.seq), uint64(r.seq))
	if s.cond {
		_, err := s.condApply(ctx, append([]yn.Mutation{arb}, then...))
		if errors.Is(err, errPrecondition) {
			return false, nil
		}
		return err == nil, err
	}
	won, err := s.insertOne(ctx, arb.Key, arb.Lo)
	if err != nil || !won {
		return false, err
	}
	_, err = s.apply(ctx, then)
	return true, err
}

// freeRows release a hold's seats and drop its expiry index entry.
func freeRows(id uint64, r holdRecord) []yn.Mutation {
	m := make([]yn.Mutation, 0, len(r.seats)+1)
	for _, seat := range r.seats {
		m = append(m, yn.Remove(takenKey(r.ev.ID, r.ev.SectionOf(seat).ID), uint64(seat)))
	}
	return append(m, yn.Remove(expKey(r.ev.ID, r.expSec), id))
}

func (s *Store) Release(ctx context.Context, ref store.HoldRef) error {
	r, err := s.lookupHold(ctx, ref)
	if err != nil {
		if errors.Is(err, store.ErrNotFound) {
			return store.ErrHoldExpired
		}
		return err
	}
	won, err := s.resolve(ctx, r, freeRows(ref.ID, r))
	if err == nil && !won {
		return store.ErrHoldExpired
	}
	return err
}

// SweepExpired scans expiry buckets up to now (plus a trailing lookback for
// late publishes), races RESOLVED for each hold, and frees the losers' seats.
// Concurrent sweepers in other processes are safe: RESOLVED picks one winner.
func (s *Store) SweepExpired(ctx context.Context, now time.Time) (int, error) {
	s.sweepMu.Lock()
	defer s.sweepMu.Unlock()
	// Bucket b holds expiries in (b-1, b] seconds; due when b*1000 <= now.
	last := now.UnixMilli() / 1000
	from := min(s.sweepCursor, last) - int64(s.opts.SweepLookback/time.Second)
	if from > last {
		return 0, nil
	}
	var buckets []yn.Expr
	for _, ev := range s.cat.Events {
		for b := from; b <= last; b++ {
			buckets = append(buckets, yn.Key(expKey(ev.ID, b)))
		}
	}
	var ids []uint64
	var err error
	if len(buckets) == 1 {
		ids, err = s.queryAll(ctx, buckets[0])
	} else {
		ids, err = s.queryAll(ctx, yn.Or(buckets...))
	}
	if err != nil {
		return 0, err
	}
	var freed atomic.Int64
	sem := make(chan struct{}, 32)
	var wg sync.WaitGroup
	var errMu sync.Mutex
	var firstErr error
	for _, id := range ids {
		wg.Add(1)
		sem <- struct{}{}
		go func(id uint64) {
			defer func() { <-sem; wg.Done() }()
			err := func() error {
				r, err := s.readHold(ctx, store.HoldRef{ID: id})
				if errors.Is(err, store.ErrNotFound) {
					return nil
				}
				if err != nil {
					return err
				}
				if r.expSec*1000 > now.UnixMilli() {
					return nil
				}
				won, err := s.resolve(ctx, r, freeRows(id, r))
				if won {
					freed.Add(1)
				}
				if err != nil || won {
					return err
				}
				// Confirmed or released concurrently; clear the stale index entry.
				_, err = s.apply(ctx, []yn.Mutation{yn.Remove(expKey(r.ev.ID, r.expSec), id)})
				return err
			}()
			if err != nil {
				errMu.Lock()
				if firstErr == nil {
					firstErr = err
				}
				errMu.Unlock()
			}
		}(id)
	}
	wg.Wait()
	if firstErr == nil {
		s.sweepCursor = last + 1
	}
	return int(freed.Load()), firstErr
}

// Availability fetches the union of the event's TAKEN keys as one bitvector
// (8 KiB per 65,536 seats) and counts per section client-side: one round trip.
func (s *Store) Availability(ctx context.Context, evID catalog.EventID) ([]store.SectionCount, error) {
	ev := s.cat.Event(evID)
	if ev == nil {
		return nil, store.ErrNotFound
	}
	keys := make([]yn.Expr, len(ev.Sections))
	for i := range ev.Sections {
		keys[i] = yn.Key(takenKey(evID, ev.Sections[i].ID))
	}
	var e yn.Expr = keys[0]
	if len(keys) > 1 {
		e = yn.Or(keys...)
	}
	bv, err := s.fetchBits(ctx, e, uint64(ev.Capacity))
	if err != nil {
		return nil, err
	}
	out := make([]store.SectionCount, len(ev.Sections))
	for i := range ev.Sections {
		sec := &ev.Sections[i]
		taken := popcount(bv, uint64(sec.Lo), uint64(sec.Hi))
		out[i] = store.SectionCount{Section: sec.ID, Total: sec.Size(), Free: sec.Size() - taken}
	}
	return out, nil
}

func (s *Store) Dump(ctx context.Context, evID catalog.EventID) (store.EventState, error) {
	ev := s.cat.Event(evID)
	st := store.EventState{Event: evID}
	if ev == nil {
		return st, store.ErrNotFound
	}
	for _, sec := range ev.Sections {
		sold, err := s.queryAll(ctx, yn.Key(soldKey(evID, sec.ID)))
		if err != nil {
			return st, err
		}
		held, err := s.queryAll(ctx, yn.AndNot(yn.Key(takenKey(evID, sec.ID)), yn.Key(soldKey(evID, sec.ID))))
		if err != nil {
			return st, err
		}
		for _, o := range sold {
			st.Sold = append(st.Sold, catalog.SeatIdx(o))
		}
		for _, o := range held {
			st.Held = append(st.Held, catalog.SeatIdx(o))
		}
	}
	return st, nil
}

var _ store.Store = (*Store)(nil)
