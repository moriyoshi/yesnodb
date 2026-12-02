package workload

import (
	"context"
	"errors"
	"fmt"
	"math"
	"math/rand/v2"
	"slices"
	"sync"
	"sync/atomic"
	"time"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/metrics"
	"ultrafastreservation/internal/store"
)

// Ledger is the client-side record of what the store told us. It is the
// ground truth the verifier holds the database to.
type Ledger struct {
	mu        sync.Mutex
	owner     map[catalog.EventID]map[catalog.SeatIdx]uint64 // confirmed seat -> hold
	unknown   map[catalog.EventID][]catalog.SeatIdx          // confirm outcome unknown
	doubles   []string                                       // seats confirmed twice
	maxExpiry time.Time
}

func newLedger() *Ledger {
	return &Ledger{owner: map[catalog.EventID]map[catalog.SeatIdx]uint64{}, unknown: map[catalog.EventID][]catalog.SeatIdx{}}
}

func (l *Ledger) held(h store.Hold) {
	l.mu.Lock()
	if h.ExpiresAt.After(l.maxExpiry) {
		l.maxExpiry = h.ExpiresAt
	}
	l.mu.Unlock()
}

func (l *Ledger) confirmed(h store.Hold) {
	l.mu.Lock()
	defer l.mu.Unlock()
	m := l.owner[h.Event]
	if m == nil {
		m = map[catalog.SeatIdx]uint64{}
		l.owner[h.Event] = m
	}
	for _, s := range h.Seats {
		if prev, dup := m[s]; dup {
			l.doubles = append(l.doubles, fmt.Sprintf("event %d seat %d confirmed by holds %d and %d", h.Event, s, prev, h.Ref.ID))
		}
		m[s] = h.Ref.ID
	}
}

func (l *Ledger) unsure(h store.Hold) {
	l.mu.Lock()
	l.unknown[h.Event] = append(l.unknown[h.Event], h.Seats...)
	l.mu.Unlock()
}

// Driver runs one workload against one store.
type Driver struct {
	Store   store.Store
	Catalog *catalog.Catalog
	Config  Config
	Rec     *metrics.Recorder
	// RunSweeper makes the driver run the expiry sweeper itself (direct
	// mode). In HTTP mode reservd sweeps.
	RunSweeper bool

	ledger    *Ledger
	inflight  atomic.Int64
	arrivals  atomic.Int64
	dropped   atomic.Int64
	sessions  sync.WaitGroup
	qtyCum    []float64
	secZipf   map[catalog.EventID][]float64 // cumulative section weights
	startTime time.Time
}

// Stats are arrival-level counters.
type Stats struct {
	Arrivals int64 `json:"arrivals"`
	Dropped  int64 `json:"dropped"`
}

func cumulative(w []float64) []float64 {
	out := make([]float64, len(w))
	sum := 0.0
	for i, v := range w {
		sum += v
		out[i] = sum
	}
	for i := range out {
		out[i] /= sum
	}
	return out
}

func pickCum(rng *rand.Rand, cum []float64) int {
	x := rng.Float64()
	i, _ := slices.BinarySearch(cum, x)
	return min(i, len(cum)-1)
}

// zipfWeights returns 1/(k+1)^s for k in [0,n).
func zipfWeights(n int, s float64) []float64 {
	w := make([]float64, n)
	for k := range w {
		w[k] = 1 / math.Pow(float64(k+1), s)
	}
	return w
}

func (d *Driver) init() {
	d.ledger = newLedger()
	d.qtyCum = cumulative(d.Config.QtyWeights)
	d.secZipf = map[catalog.EventID][]float64{}
	for _, ev := range d.Catalog.Events {
		d.secZipf[ev.ID] = cumulative(zipfWeights(len(ev.Sections), d.Config.SectionSkew))
	}
}

// Run executes the arrival phase, waits for sessions, drains expiries and
// returns the ledger. ctx cancellation aborts early.
func (d *Driver) Run(ctx context.Context) (*Ledger, Stats) {
	d.init()
	d.startTime = d.Rec.Start()
	cfg := d.Config

	sweepCtx, stopSweep := context.WithCancel(ctx)
	defer stopSweep()
	var sweepWG sync.WaitGroup
	if d.RunSweeper {
		sweepWG.Add(1)
		go func() {
			defer sweepWG.Done()
			t := time.NewTicker(cfg.SweepInterval)
			defer t.Stop()
			for {
				select {
				case <-sweepCtx.Done():
					return
				case <-t.C:
				}
				d.sweepOnce(sweepCtx)
			}
		}()
	}

	arrCtx, stopArr := context.WithTimeout(ctx, cfg.Duration)
	defer stopArr()
	var genWG sync.WaitGroup
	for i, el := range cfg.Events {
		genWG.Add(1)
		go func(i int, el EventLoad) {
			defer genWG.Done()
			d.generate(arrCtx, el, rand.New(rand.NewPCG(cfg.Seed, uint64(i)+1)))
		}(i, el)
	}
	genWG.Wait()

	// Let in-flight sessions finish (they are bounded by think time and
	// request timeouts).
	done := make(chan struct{})
	go func() { d.sessions.Wait(); close(done) }()
	select {
	case <-done:
	case <-ctx.Done():
	}
	return d.ledger, Stats{Arrivals: d.arrivals.Load(), Dropped: d.dropped.Load()}
}

func (d *Driver) sweepOnce(ctx context.Context) (int, error) {
	began := time.Now()
	n, err := d.Store.SweepExpired(ctx, began)
	out := metrics.OK
	if err != nil {
		out = metrics.Error
	}
	d.Rec.Record("sweep", began, time.Since(began), out)
	if n > 0 {
		d.Rec.Add("expired", began, int64(n))
	}
	return n, err
}

// Drain waits until every hold the ledger saw has expired, sweeps until
// nothing is left, and returns how many holds the final sweeps released.
func (d *Driver) Drain(ctx context.Context) (int, error) {
	d.ledger.mu.Lock()
	until := d.ledger.maxExpiry.Add(1500 * time.Millisecond)
	d.ledger.mu.Unlock()
	if w := time.Until(until); w > 0 {
		select {
		case <-time.After(w):
		case <-ctx.Done():
			return 0, ctx.Err()
		}
	}
	total := 0
	for i := 0; i < 20; i++ {
		n, err := d.Store.SweepExpired(ctx, time.Now())
		if err != nil {
			return total, err
		}
		total += n
		if n == 0 && i > 0 {
			break
		}
	}
	return total, nil
}

// generate emits a non-homogeneous Poisson arrival process (by thinning)
// for one event. Arrivals are scheduled on the wall clock and never wait for
// earlier sessions: the load is open-loop, so a slow backend sees a growing
// backlog instead of a politely reduced request rate.
func (d *Driver) generate(ctx context.Context, el EventLoad, rng *rand.Rand) {
	peak := math.Max(el.PeakRate, el.BaseRate)
	if peak <= 0 {
		return
	}
	next := d.startTime
	for {
		next = next.Add(time.Duration(rng.ExpFloat64() / peak * float64(time.Second)))
		if w := time.Until(next); w > 0 {
			t := time.NewTimer(w)
			select {
			case <-ctx.Done():
				t.Stop()
				return
			case <-t.C:
			}
		} else if ctx.Err() != nil {
			return
		}
		if rng.Float64()*peak > el.Rate(next.Sub(d.startTime)) {
			continue // thinned
		}
		d.arrivals.Add(1)
		d.Rec.Add("arrivals", next, 1)
		if d.inflight.Load() >= int64(d.Config.MaxInflight) {
			d.dropped.Add(1)
			d.Rec.Add("dropped", next, 1)
			continue
		}
		d.inflight.Add(1)
		d.sessions.Add(1)
		seed := rng.Uint64()
		go func() {
			defer d.sessions.Done()
			defer d.inflight.Add(-1)
			d.session(el.Event, rand.New(rand.NewPCG(seed, seed>>1|1)))
		}()
	}
}

func classify(err error) metrics.Outcome {
	switch {
	case err == nil:
		return metrics.OK
	case errors.Is(err, store.ErrSeatTaken), errors.Is(err, store.ErrSoldOut), errors.Is(err, store.ErrHoldExpired):
		return metrics.Conflict
	}
	return metrics.Error
}

func (d *Driver) timed(op string, fn func(ctx context.Context) error) error {
	ctx, cancel := context.WithTimeout(context.Background(), d.Config.RequestTimeout)
	defer cancel()
	began := time.Now()
	err := fn(ctx)
	d.Rec.Record(op, began, time.Since(began), classify(err))
	return err
}

func (d *Driver) session(evID catalog.EventID, rng *rand.Rand) {
	cfg := &d.Config
	ev := d.Catalog.Event(evID)
	total := cfg.PBrowse + cfg.PBest + cfg.PPick
	x := rng.Float64() * total
	browseOnly := x < cfg.PBrowse
	best := !browseOnly && x < cfg.PBrowse+cfg.PBest

	if browseOnly || rng.Float64() < cfg.BrowseFirst {
		_ = d.timed("browse", func(ctx context.Context) error {
			_, err := d.Store.Availability(ctx, evID)
			return err
		})
		if browseOnly {
			return
		}
	}
	qty := 1 + pickCum(rng, d.qtyCum)

	var h store.Hold
	var err error
	for attempt := 0; attempt <= cfg.UserRetries; attempt++ {
		sec := &ev.Sections[pickCum(rng, d.secZipf[evID])]
		if attempt > 0 {
			sec = &ev.Sections[rng.IntN(len(ev.Sections))] // look elsewhere
		}
		if best {
			err = d.timed("hold_best", func(ctx context.Context) error {
				h, err = d.Store.HoldBest(ctx, evID, sec.ID, qty, cfg.TTL)
				return err
			})
		} else {
			seats := d.pickSeats(rng, sec, qty)
			err = d.timed("hold_pick", func(ctx context.Context) error {
				h, err = d.Store.HoldSeats(ctx, evID, seats, cfg.TTL)
				return err
			})
		}
		if err == nil || classify(err) == metrics.Error {
			break
		}
	}
	if err != nil {
		return
	}
	d.ledger.held(h)
	d.Rec.Add(fmt.Sprintf("held/%d", evID), time.Now(), int64(len(h.Seats)))

	// Think.
	think := cfg.ThinkMin
	if cfg.ThinkMax > cfg.ThinkMin {
		think += time.Duration(rng.Int64N(int64(cfg.ThinkMax - cfg.ThinkMin)))
	}
	time.Sleep(think)

	y := rng.Float64()
	switch {
	case y < cfg.PAbandon:
		return // the sweeper will expire it
	case y < cfg.PAbandon+cfg.PRelease:
		_ = d.timed("release", func(ctx context.Context) error { return d.Store.Release(ctx, h.Ref) })
		return
	}
	err = d.timed("confirm", func(ctx context.Context) error { return d.Store.Confirm(ctx, h.Ref) })
	switch classify(err) {
	case metrics.OK:
		d.ledger.confirmed(h)
		d.Rec.Add(fmt.Sprintf("sold/%d", evID), time.Now(), int64(len(h.Seats)))
	case metrics.Error:
		d.ledger.unsure(h)
	}
}

// pickSeats chooses qty adjacent seats in one row: a popular row (Zipf, front
// first) and a uniformly random start within it.
func (d *Driver) pickSeats(rng *rand.Rand, sec *catalog.Section, qty int) []catalog.SeatIdx {
	rows := sec.Rows
	if d.Config.FrontRows > 0 {
		rows = min(rows, d.Config.FrontRows)
	}
	row := min(int(zipfIndex(rng, rows, d.Config.RowSkew)), rows-1)
	qty = min(qty, sec.SeatsPerRow)
	start := rng.IntN(sec.SeatsPerRow - qty + 1)
	out := make([]catalog.SeatIdx, qty)
	for i := range out {
		out[i] = sec.Seat(row, start+i)
	}
	return out
}

// zipfIndex samples k in [0,n) with P(k) ∝ 1/(k+1)^s (inverse-CDF on the fly;
// n is a row count, so this stays cheap).
func zipfIndex(rng *rand.Rand, n int, s float64) int {
	if n <= 1 {
		return 0
	}
	norm := 0.0
	for k := 0; k < n; k++ {
		norm += 1 / math.Pow(float64(k+1), s)
	}
	x := rng.Float64() * norm
	for k := 0; k < n; k++ {
		x -= 1 / math.Pow(float64(k+1), s)
		if x <= 0 {
			return k
		}
	}
	return n - 1
}
