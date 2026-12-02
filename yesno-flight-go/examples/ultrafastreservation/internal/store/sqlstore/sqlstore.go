// Package sqlstore implements store.Store on stock SQL databases: SQLite,
// PostgreSQL and MySQL. One implementation serves all three; a Dialect only
// supplies DDL, placeholder style and error classification.
//
// The model is the textbook one: a seats table with one row per seat carrying
// a status and the owning hold, and a holds table. Every state transition is a
// conditional UPDATE inside a transaction at READ COMMITTED (SQLite: a single
// serialized writer), so double-booking is prevented by the row lock and the
// status re-check, not by the application.
package sqlstore

import (
	"context"
	"database/sql"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"sync/atomic"
	"time"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

// Seat and hold status values.
const (
	seatFree = 0
	seatHeld = 1
	seatSold = 2

	holdLive      = 0
	holdConfirmed = 1
	holdExpired   = 2
	holdReleased  = 3
)

// Dialect captures per-database differences.
type Dialect interface {
	Name() string
	// Schema returns DROP+CREATE statements.
	Schema() []string
	// Rebind converts '?' placeholders if needed.
	Rebind(q string) string
	// SkipLocked is the suffix for row-locking SELECTs ("" for SQLite).
	SkipLocked() string
	// InsertHold inserts a live hold and returns its id.
	InsertHold(ctx context.Context, tx *sql.Tx, ev catalog.EventID, expiresMs int64) (uint64, error)
	// Retryable classifies deadlocks, serialization failures and busy errors.
	Retryable(err error) bool
}

// Store is a SQL-backed store.Store.
type Store struct {
	d       Dialect
	w       *sql.DB // writes
	r       *sql.DB // reads (may equal w)
	cat     *catalog.Catalog
	now     store.Clock
	info    map[string]string
	retries atomic.Uint64
	// calls, when set, routes hold, confirm and release through one
	// server-side routine call each (see procs.go).
	calls *procCalls
	// counters keeps per-section free counts in section_free (see counters.go).
	counters bool
}

// New wraps opened handles. r may be nil to read through w.
func New(d Dialect, w, r *sql.DB, cat *catalog.Catalog, info map[string]string) *Store {
	if r == nil {
		r = w
	}
	if info == nil {
		info = map[string]string{}
	}
	info["backend"] = d.Name()
	return &Store{d: d, w: w, r: r, cat: cat, now: time.Now, info: info}
}

// SetClock replaces the time source (tests).
func (s *Store) SetClock(c store.Clock) { s.now = c }

func (s *Store) Name() string            { return s.d.Name() }
func (s *Store) Info() map[string]string { return s.info }
func (s *Store) Retries() uint64         { return s.retries.Load() }
func (s *Store) q(query string) string   { return s.d.Rebind(query) }
func (s *Store) Close() error {
	err := s.w.Close()
	if s.r != s.w {
		err = errors.Join(err, s.r.Close())
	}
	return err
}

// Reset recreates the schema and loads one free row per seat.
func (s *Store) Reset(ctx context.Context) error {
	for _, stmt := range s.d.Schema() {
		if _, err := s.w.ExecContext(ctx, stmt); err != nil {
			return fmt.Errorf("%s: %q: %w", s.d.Name(), stmt, err)
		}
	}
	const batch = 2000
	var sb strings.Builder
	for _, ev := range s.cat.Events {
		tx, err := s.w.BeginTx(ctx, nil)
		if err != nil {
			return err
		}
		n := 0
		flush := func() error {
			if n == 0 {
				return nil
			}
			_, err := tx.ExecContext(ctx, sb.String())
			sb.Reset()
			n = 0
			return err
		}
		for _, sec := range ev.Sections {
			for seat := sec.Lo; seat < sec.Hi; seat++ {
				if n == 0 {
					sb.WriteString("INSERT INTO seats (event_id, seat_idx, section_id, status) VALUES ")
				} else {
					sb.WriteByte(',')
				}
				fmt.Fprintf(&sb, "(%d,%d,%d,0)", ev.ID, seat, sec.ID)
				n++
				if n == batch {
					if err := flush(); err != nil {
						tx.Rollback()
						return err
					}
				}
			}
		}
		if err := flush(); err != nil {
			tx.Rollback()
			return err
		}
		if err := tx.Commit(); err != nil {
			return err
		}
	}
	if s.counters {
		if err := s.resetCounters(ctx); err != nil {
			return err
		}
	}
	if s.calls != nil {
		for _, stmt := range s.calls.ddl(s.counters) {
			if _, err := s.w.ExecContext(ctx, stmt); err != nil {
				return fmt.Errorf("%s: %q: %w", s.d.Name(), stmt, err)
			}
		}
	}
	return s.analyze(ctx)
}

func (s *Store) analyze(ctx context.Context) error {
	var stmts []string
	switch s.d.Name() {
	case "postgres":
		stmts = []string{"ANALYZE seats", "ANALYZE holds"}
	case "mysql":
		stmts = []string{"ANALYZE TABLE seats", "ANALYZE TABLE holds"}
	case "sqlite":
		stmts = []string{"ANALYZE"}
	}
	for _, st := range stmts {
		if _, err := s.w.ExecContext(ctx, st); err != nil {
			return err
		}
	}
	return nil
}

// tx runs fn in a write transaction with the shared retry policy. fn's
// domain errors (ErrSeatTaken etc.) roll back and are returned unretried.
func (s *Store) tx(ctx context.Context, fn func(*sql.Tx) error) error {
	return store.Retry(ctx, s.d.Retryable, &s.retries, func() error {
		tx, err := s.w.BeginTx(ctx, nil)
		if err != nil {
			return err
		}
		if err := fn(tx); err != nil {
			tx.Rollback()
			return err
		}
		return tx.Commit()
	})
}

// call runs a boolean stored function; false means the hold was not live.
func (s *Store) call(ctx context.Context, q string, args ...any) error {
	var ok bool
	err := store.Retry(ctx, s.d.Retryable, &s.retries, func() error {
		return s.w.QueryRowContext(ctx, q, args...).Scan(&ok)
	})
	if err == nil && !ok {
		err = store.ErrHoldExpired
	}
	return err
}

// pgArray renders seats as a PostgreSQL array literal.
func pgArray(seats []catalog.SeatIdx) string {
	l := inList(seats)
	return "{" + l[1:len(l)-1] + "}"
}

func inList(seats []catalog.SeatIdx) string {
	var b strings.Builder
	b.WriteByte('(')
	for i, s := range seats {
		if i > 0 {
			b.WriteByte(',')
		}
		b.WriteString(strconv.FormatUint(uint64(s), 10))
	}
	b.WriteByte(')')
	return b.String()
}

func idList(ids []uint64) string {
	var b strings.Builder
	b.WriteByte('(')
	for i, id := range ids {
		if i > 0 {
			b.WriteByte(',')
		}
		b.WriteString(strconv.FormatUint(id, 10))
	}
	b.WriteByte(')')
	return b.String()
}

func (s *Store) HoldSeats(ctx context.Context, evID catalog.EventID, seats []catalog.SeatIdx, ttl time.Duration) (store.Hold, error) {
	ev := s.cat.Event(evID)
	seats, err := store.ValidateSeats(ev, seats)
	if err != nil {
		return store.Hold{}, err
	}
	exp := s.now().Add(ttl)
	var id uint64
	if s.calls != nil {
		err = store.Retry(ctx, s.d.Retryable, &s.retries, func() error {
			return s.w.QueryRowContext(ctx, s.calls.holdSeats, evID, exp.UnixMilli(), s.calls.seatsArg(seats)).Scan(&id)
		})
		if err == nil && id == 0 {
			err = store.ErrSeatTaken
		}
		if err != nil {
			return store.Hold{}, err
		}
		return store.Hold{Ref: store.HoldRef{ID: id}, Event: evID, Seats: seats, ExpiresAt: exp}, nil
	}
	err = s.tx(ctx, func(tx *sql.Tx) error {
		var err error
		if id, err = s.d.InsertHold(ctx, tx, evID, exp.UnixMilli()); err != nil {
			return err
		}
		res, err := tx.ExecContext(ctx, s.q("UPDATE seats SET status=1, hold_id=? WHERE event_id=? AND seat_idx IN "+inList(seats)+" AND status=0"), id, evID)
		if err != nil {
			return err
		}
		n, err := res.RowsAffected()
		if err != nil {
			return err
		}
		if int(n) != len(seats) {
			return store.ErrSeatTaken
		}
		if s.counters {
			return s.adjust(ctx, tx, takeDeltas(ev, id, seats))
		}
		return nil
	})
	if err != nil {
		return store.Hold{}, err
	}
	return store.Hold{Ref: store.HoldRef{ID: id}, Event: evID, Seats: seats, ExpiresAt: exp}, nil
}

func (s *Store) HoldBest(ctx context.Context, evID catalog.EventID, secID catalog.SectionID, n int, ttl time.Duration) (store.Hold, error) {
	ev := s.cat.Event(evID)
	if ev == nil || ev.Section(secID) == nil {
		return store.Hold{}, store.ErrNotFound
	}
	if n < 1 || n > 16 {
		return store.Hold{}, fmt.Errorf("%w: need 1..16 seats", store.ErrInvalid)
	}
	exp := s.now().Add(ttl)
	var id uint64
	var seats []catalog.SeatIdx
	if s.calls != nil {
		var picked sql.NullString
		err := store.Retry(ctx, s.d.Retryable, &s.retries, func() error {
			return s.w.QueryRowContext(ctx, s.calls.holdBest, evID, secID, n, exp.UnixMilli()).Scan(&id, &picked)
		})
		if err != nil {
			return store.Hold{}, err
		}
		if id == 0 {
			return store.Hold{}, store.ErrSoldOut
		}
		for _, f := range strings.Split(picked.String, ",") {
			v, err := strconv.ParseUint(f, 10, 32)
			if err != nil {
				return store.Hold{}, fmt.Errorf("hold_best routine: bad seat list %q", picked.String)
			}
			seats = append(seats, catalog.SeatIdx(v))
		}
		return store.Hold{Ref: store.HoldRef{ID: id}, Event: evID, Seats: seats, ExpiresAt: exp}, nil
	}
	err := s.tx(ctx, func(tx *sql.Tx) error {
		seats = seats[:0]
		rows, err := tx.QueryContext(ctx, s.q("SELECT seat_idx FROM seats WHERE event_id=? AND section_id=? AND status=0 ORDER BY seat_idx LIMIT ?"+s.d.SkipLocked()), evID, secID, n)
		if err != nil {
			return err
		}
		for rows.Next() {
			var v uint32
			if err := rows.Scan(&v); err != nil {
				rows.Close()
				return err
			}
			seats = append(seats, catalog.SeatIdx(v))
		}
		rows.Close()
		if err := rows.Err(); err != nil {
			return err
		}
		if len(seats) < n {
			return store.ErrSoldOut
		}
		if id, err = s.d.InsertHold(ctx, tx, evID, exp.UnixMilli()); err != nil {
			return err
		}
		res, err := tx.ExecContext(ctx, s.q("UPDATE seats SET status=1, hold_id=? WHERE event_id=? AND seat_idx IN "+inList(seats)+" AND status=0"), id, evID)
		if err != nil {
			return err
		}
		if k, err := res.RowsAffected(); err != nil {
			return err
		} else if int(k) != n {
			// Cannot happen with row locks held; defensive.
			return store.ErrSeatTaken
		}
		if s.counters {
			return s.adjust(ctx, tx, []counterDelta{{evID, int(secID), int(id % stripes), -n}})
		}
		return nil
	})
	if err != nil {
		return store.Hold{}, err
	}
	return store.Hold{Ref: store.HoldRef{ID: id}, Event: evID, Seats: append([]catalog.SeatIdx(nil), seats...), ExpiresAt: exp}, nil
}

func (s *Store) Confirm(ctx context.Context, ref store.HoldRef) error {
	nowMs := s.now().UnixMilli()
	if s.calls != nil {
		return s.call(ctx, s.calls.confirm, ref.ID, nowMs)
	}
	return s.tx(ctx, func(tx *sql.Tx) error {
		res, err := tx.ExecContext(ctx, s.q("UPDATE holds SET status=1 WHERE hold_id=? AND status=0 AND expires_at>?"), ref.ID, nowMs)
		if err != nil {
			return err
		}
		if n, err := res.RowsAffected(); err != nil {
			return err
		} else if n != 1 {
			return store.ErrHoldExpired
		}
		_, err = tx.ExecContext(ctx, s.q("UPDATE seats SET status=2 WHERE hold_id=? AND status=1"), ref.ID)
		return err
	})
}

func (s *Store) Release(ctx context.Context, ref store.HoldRef) error {
	if s.calls != nil {
		return s.call(ctx, s.calls.release, ref.ID)
	}
	return s.tx(ctx, func(tx *sql.Tx) error {
		res, err := tx.ExecContext(ctx, s.q("UPDATE holds SET status=3 WHERE hold_id=? AND status=0"), ref.ID)
		if err != nil {
			return err
		}
		if n, err := res.RowsAffected(); err != nil {
			return err
		} else if n != 1 {
			return store.ErrHoldExpired
		}
		var ds []counterDelta
		if s.counters {
			if ds, err = s.freeDeltas(ctx, tx, idList([]uint64{ref.ID})); err != nil {
				return err
			}
		}
		if _, err = tx.ExecContext(ctx, s.q("UPDATE seats SET status=0, hold_id=NULL WHERE hold_id=? AND status=1"), ref.ID); err != nil {
			return err
		}
		return s.adjust(ctx, tx, ds)
	})
}

func (s *Store) SweepExpired(ctx context.Context, now time.Time) (int, error) {
	const batch = 500
	total := 0
	for {
		var ids []uint64
		err := s.tx(ctx, func(tx *sql.Tx) error {
			ids = ids[:0]
			rows, err := tx.QueryContext(ctx, s.q("SELECT hold_id FROM holds WHERE status=0 AND expires_at<=? ORDER BY expires_at LIMIT "+strconv.Itoa(batch)+s.d.SkipLocked()), now.UnixMilli())
			if err != nil {
				return err
			}
			for rows.Next() {
				var id uint64
				if err := rows.Scan(&id); err != nil {
					rows.Close()
					return err
				}
				ids = append(ids, id)
			}
			rows.Close()
			if err := rows.Err(); err != nil {
				return err
			}
			if len(ids) == 0 {
				return nil
			}
			in := idList(ids)
			if _, err := tx.ExecContext(ctx, "UPDATE holds SET status=2 WHERE hold_id IN "+in+" AND status=0"); err != nil {
				return err
			}
			var ds []counterDelta
			if s.counters {
				if ds, err = s.freeDeltas(ctx, tx, in); err != nil {
					return err
				}
			}
			if _, err = tx.ExecContext(ctx, "UPDATE seats SET status=0, hold_id=NULL WHERE hold_id IN "+in+" AND status=1"); err != nil {
				return err
			}
			return s.adjust(ctx, tx, ds)
		})
		if err != nil {
			return total, err
		}
		total += len(ids)
		if len(ids) < batch {
			return total, nil
		}
	}
}

func (s *Store) Availability(ctx context.Context, evID catalog.EventID) ([]store.SectionCount, error) {
	ev := s.cat.Event(evID)
	if ev == nil {
		return nil, store.ErrNotFound
	}
	q := "SELECT section_id, COUNT(*) FROM seats WHERE event_id=? AND status=0 GROUP BY section_id"
	if s.counters {
		q = "SELECT section_id, SUM(free) FROM section_free WHERE event_id=? GROUP BY section_id"
	}
	rows, err := s.r.QueryContext(ctx, s.q(q), evID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := make([]store.SectionCount, len(ev.Sections))
	for i := range ev.Sections {
		out[i] = store.SectionCount{Section: ev.Sections[i].ID, Total: ev.Sections[i].Size()}
	}
	for rows.Next() {
		var sec, n int
		if err := rows.Scan(&sec, &n); err != nil {
			return nil, err
		}
		if sec >= 0 && sec < len(out) {
			out[sec].Free = n
		}
	}
	return out, rows.Err()
}

func (s *Store) Dump(ctx context.Context, evID catalog.EventID) (store.EventState, error) {
	st := store.EventState{Event: evID}
	rows, err := s.w.QueryContext(ctx, s.q("SELECT seat_idx, status FROM seats WHERE event_id=? AND status<>0 ORDER BY seat_idx"), evID)
	if err != nil {
		return st, err
	}
	defer rows.Close()
	for rows.Next() {
		var seat uint32
		var status int
		if err := rows.Scan(&seat, &status); err != nil {
			return st, err
		}
		switch status {
		case seatSold:
			st.Sold = append(st.Sold, catalog.SeatIdx(seat))
		case seatHeld:
			st.Held = append(st.Held, catalog.SeatIdx(seat))
		}
	}
	return st, rows.Err()
}

var _ store.Store = (*Store)(nil)
