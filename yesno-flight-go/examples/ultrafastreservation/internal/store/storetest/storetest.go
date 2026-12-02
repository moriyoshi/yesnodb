// Package storetest is a backend-agnostic conformance and concurrency suite
// for store.Store implementations.
package storetest

import (
	"context"
	"errors"
	"math/rand/v2"
	"slices"
	"strconv"
	"sync"
	"testing"
	"time"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

// Factory opens a fresh store over cat. The suite calls Reset itself.
type Factory func(t *testing.T, cat *catalog.Catalog) store.Store

// Run executes the whole suite.
func Run(t *testing.T, open Factory) {
	cat := catalog.MustGenerate(catalog.SmallSpec())
	fresh := func(t *testing.T) store.Store {
		s := open(t, cat)
		if err := s.Reset(context.Background()); err != nil {
			t.Fatalf("reset: %v", err)
		}
		t.Cleanup(func() { s.Close() })
		return s
	}
	t.Run("HoldConfirm", func(t *testing.T) { testHoldConfirm(t, fresh(t), cat) })
	t.Run("AllOrNothing", func(t *testing.T) { testAllOrNothing(t, fresh(t), cat) })
	t.Run("HoldBest", func(t *testing.T) { testHoldBest(t, fresh(t), cat) })
	t.Run("ReleaseAndExpiry", func(t *testing.T) { testReleaseAndExpiry(t, fresh(t), cat) })
	t.Run("ConcurrentNoDoubleBooking", func(t *testing.T) { testConcurrent(t, fresh(t), cat) })
	t.Run("ConfirmVersusSweep", func(t *testing.T) { testConfirmVsSweep(t, fresh(t), cat) })
}

var ctx = context.Background()

func free(t *testing.T, s store.Store, ev catalog.EventID) int {
	t.Helper()
	av, err := s.Availability(ctx, ev)
	if err != nil {
		t.Fatalf("availability: %v", err)
	}
	n := 0
	for _, c := range av {
		n += c.Free
	}
	return n
}

// eventually retries cond for backends whose reads are snapshot-lagged.
func eventually(t *testing.T, what string, cond func() (bool, string)) {
	t.Helper()
	deadline := time.Now().Add(3 * time.Second)
	for {
		ok, msg := cond()
		if ok {
			return
		}
		if time.Now().After(deadline) {
			t.Fatalf("%s: %s", what, msg)
		}
		time.Sleep(5 * time.Millisecond)
	}
}

func testHoldConfirm(t *testing.T, s store.Store, cat *catalog.Catalog) {
	ev := cat.Events[0]
	h, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{5, 3, 4}, time.Minute)
	if err != nil {
		t.Fatalf("hold: %v", err)
	}
	if !slices.Equal(h.Seats, []catalog.SeatIdx{3, 4, 5}) {
		t.Fatalf("seats = %v", h.Seats)
	}
	eventually(t, "free after hold", func() (bool, string) {
		n := free(t, s, ev.ID)
		return n == ev.Capacity-3, "free=" + itoa(n)
	})
	if _, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{4}, time.Minute); !errors.Is(err, store.ErrSeatTaken) {
		t.Fatalf("second hold err = %v, want ErrSeatTaken", err)
	}
	if err := s.Confirm(ctx, h.Ref); err != nil {
		t.Fatalf("confirm: %v", err)
	}
	if err := s.Confirm(ctx, h.Ref); !errors.Is(err, store.ErrHoldExpired) {
		t.Fatalf("double confirm err = %v", err)
	}
	if err := s.Release(ctx, h.Ref); !errors.Is(err, store.ErrHoldExpired) {
		t.Fatalf("release after confirm err = %v", err)
	}
	eventually(t, "dump", func() (bool, string) {
		st, err := s.Dump(ctx, ev.ID)
		if err != nil {
			return false, err.Error()
		}
		return slices.Equal(st.Sold, h.Seats) && len(st.Held) == 0, "sold/held mismatch"
	})
}

func testAllOrNothing(t *testing.T, s store.Store, cat *catalog.Catalog) {
	ev := cat.Events[0]
	if _, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{10, 11}, time.Minute); err != nil {
		t.Fatal(err)
	}
	if _, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{11, 12, 13}, time.Minute); !errors.Is(err, store.ErrSeatTaken) {
		t.Fatalf("overlap err = %v", err)
	}
	// 12 and 13 must have been rolled back.
	h, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{12, 13}, time.Minute)
	if err != nil {
		t.Fatalf("12,13 should be free after rollback: %v", err)
	}
	if len(h.Seats) != 2 {
		t.Fatal(h.Seats)
	}
	if _, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{catalog.SeatIdx(ev.Capacity)}, time.Minute); !errors.Is(err, store.ErrInvalid) {
		t.Fatalf("out of range err = %v", err)
	}
}

func testHoldBest(t *testing.T, s store.Store, cat *catalog.Catalog) {
	ev := cat.Events[1]
	sec := ev.Sections[0]
	if _, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{sec.Lo + 1}, time.Minute); err != nil {
		t.Fatal(err)
	}
	h, err := s.HoldBest(ctx, ev.ID, sec.ID, 3, time.Minute)
	if err != nil {
		t.Fatal(err)
	}
	want := []catalog.SeatIdx{sec.Lo, sec.Lo + 2, sec.Lo + 3}
	if !slices.Equal(h.Seats, want) {
		t.Fatalf("best = %v, want %v", h.Seats, want)
	}
	h2, err := s.HoldBest(ctx, ev.ID, sec.ID, 2, time.Minute)
	if err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(h2.Seats, []catalog.SeatIdx{sec.Lo + 4, sec.Lo + 5}) {
		t.Fatalf("best2 = %v", h2.Seats)
	}
	// Exhaust the section.
	left := sec.Size() - 6
	for left > 0 {
		k := min(left, 16)
		if _, err := s.HoldBest(ctx, ev.ID, sec.ID, k, time.Minute); err != nil {
			t.Fatalf("exhaust (%d left): %v", left, err)
		}
		left -= k
	}
	if _, err := s.HoldBest(ctx, ev.ID, sec.ID, 1, time.Minute); !errors.Is(err, store.ErrSoldOut) {
		t.Fatalf("sold out err = %v", err)
	}
}

func testReleaseAndExpiry(t *testing.T, s store.Store, cat *catalog.Catalog) {
	ev := cat.Events[0]
	h, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{20, 21}, time.Minute)
	if err != nil {
		t.Fatal(err)
	}
	if err := s.Release(ctx, h.Ref); err != nil {
		t.Fatalf("release: %v", err)
	}
	if err := s.Confirm(ctx, h.Ref); !errors.Is(err, store.ErrHoldExpired) {
		t.Fatalf("confirm after release err = %v", err)
	}
	if _, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{20, 21}, time.Minute); err != nil {
		t.Fatalf("rehold after release: %v", err)
	}

	short, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{30}, 300*time.Millisecond)
	if err != nil {
		t.Fatal(err)
	}
	// Backends may round expiry up (yesno: whole seconds); honor what they report.
	time.Sleep(time.Until(short.ExpiresAt) + 50*time.Millisecond)
	if err := s.Confirm(ctx, short.Ref); !errors.Is(err, store.ErrHoldExpired) {
		t.Fatalf("confirm after expiry err = %v", err)
	}
	n, err := s.SweepExpired(ctx, time.Now())
	if err != nil {
		t.Fatal(err)
	}
	if n < 1 {
		t.Fatalf("swept %d, want >= 1", n)
	}
	if _, err := s.HoldSeats(ctx, ev.ID, []catalog.SeatIdx{30}, time.Minute); err != nil {
		t.Fatalf("rehold after sweep: %v", err)
	}
}

func testConcurrent(t *testing.T, s store.Store, cat *catalog.Catalog) {
	ev := cat.Events[0]
	sec := ev.Sections[0]
	var mu sync.Mutex
	var won []store.Hold
	var wg sync.WaitGroup
	const workers = 48
	deadline := time.Now().Add(2 * time.Second)
	for w := 0; w < workers; w++ {
		wg.Add(1)
		go func(w int) {
			defer wg.Done()
			rng := rand.New(rand.NewPCG(uint64(w), 1))
			for time.Now().Before(deadline) {
				var h store.Hold
				var err error
				if rng.IntN(2) == 0 {
					// Pick 1-4 adjacent seats in the first rows: hot.
					start := sec.Lo + catalog.SeatIdx(rng.IntN(min(sec.Size(), 60)))
					k := 1 + rng.IntN(4)
					var seats []catalog.SeatIdx
					for i := 0; i < k && start+catalog.SeatIdx(i) < sec.Hi; i++ {
						seats = append(seats, start+catalog.SeatIdx(i))
					}
					h, err = s.HoldSeats(ctx, ev.ID, seats, time.Minute)
				} else {
					h, err = s.HoldBest(ctx, ev.ID, sec.ID, 1+rng.IntN(4), time.Minute)
				}
				switch {
				case err == nil:
					mu.Lock()
					won = append(won, h)
					mu.Unlock()
				case errors.Is(err, store.ErrSeatTaken), errors.Is(err, store.ErrSoldOut):
				default:
					t.Errorf("unexpected: %v", err)
					return
				}
			}
		}(w)
	}
	wg.Wait()
	owner := map[catalog.SeatIdx]uint64{}
	for _, h := range won {
		for _, seat := range h.Seats {
			if prev, dup := owner[seat]; dup {
				t.Fatalf("seat %d held by both %d and %d", seat, prev, h.Ref.ID)
			}
			owner[seat] = h.Ref.ID
		}
	}
	t.Logf("%d holds, %d seats", len(won), len(owner))
	// Confirm half, release the rest, concurrently.
	for i, h := range won {
		wg.Add(1)
		go func(i int, h store.Hold) {
			defer wg.Done()
			var err error
			if i%2 == 0 {
				err = s.Confirm(ctx, h.Ref)
			} else {
				err = s.Release(ctx, h.Ref)
			}
			if err != nil {
				t.Errorf("resolve %d: %v", h.Ref.ID, err)
			}
		}(i, h)
	}
	wg.Wait()
	var wantSold []catalog.SeatIdx
	for i, h := range won {
		if i%2 == 0 {
			wantSold = append(wantSold, h.Seats...)
		}
	}
	slices.Sort(wantSold)
	eventually(t, "sold set", func() (bool, string) {
		st, err := s.Dump(ctx, ev.ID)
		if err != nil {
			return false, err.Error()
		}
		if len(st.Held) != 0 {
			return false, "held=" + itoa(len(st.Held))
		}
		return slices.Equal(st.Sold, wantSold), "sold " + itoa(len(st.Sold)) + " want " + itoa(len(wantSold))
	})
	availMatchesDump(t, s, ev)
}

func testConfirmVsSweep(t *testing.T, s store.Store, cat *catalog.Catalog) {
	ev := cat.Events[1]
	const ttl = 150 * time.Millisecond
	var holds []store.Hold
	for i := 0; len(holds) < 120 && i < 1000; i++ {
		h, err := s.HoldBest(ctx, ev.ID, ev.Sections[i%len(ev.Sections)].ID, 2, ttl)
		if errors.Is(err, store.ErrSoldOut) {
			continue
		}
		if err != nil {
			t.Fatal(err)
		}
		holds = append(holds, h)
	}
	if len(holds) < 120 {
		t.Fatalf("only %d holds", len(holds))
	}
	// Race confirms against sweepers right around the expiry instant.
	wait := time.Until(holds[0].ExpiresAt) - 20*time.Millisecond
	time.Sleep(max(wait, 0))
	stop := make(chan struct{})
	var wg sync.WaitGroup
	for k := 0; k < 3; k++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for {
				select {
				case <-stop:
					return
				default:
				}
				if _, err := s.SweepExpired(ctx, time.Now()); err != nil {
					t.Errorf("sweep: %v", err)
					return
				}
			}
		}()
	}
	confirmed := make([]bool, len(holds))
	for i, h := range holds {
		wg.Add(1)
		go func(i int, h store.Hold) {
			defer wg.Done()
			time.Sleep(time.Duration(rand.IntN(40)) * time.Millisecond)
			err := s.Confirm(ctx, h.Ref)
			switch {
			case err == nil:
				confirmed[i] = true
			case errors.Is(err, store.ErrHoldExpired):
			default:
				t.Errorf("confirm: %v", err)
			}
		}(i, h)
	}
	latest := holds[0].ExpiresAt
	for _, h := range holds {
		if h.ExpiresAt.After(latest) {
			latest = h.ExpiresAt
		}
	}
	time.Sleep(time.Until(latest) + 100*time.Millisecond)
	close(stop)
	wg.Wait()
	if _, err := s.SweepExpired(ctx, time.Now()); err != nil {
		t.Fatal(err)
	}
	var wantSold []catalog.SeatIdx
	nc := 0
	for i, h := range holds {
		if confirmed[i] {
			nc++
			wantSold = append(wantSold, h.Seats...)
		}
	}
	slices.Sort(wantSold)
	t.Logf("%d/%d confirmed before expiry", nc, len(holds))
	eventually(t, "state after race", func() (bool, string) {
		st, err := s.Dump(ctx, ev.ID)
		if err != nil {
			return false, err.Error()
		}
		if len(st.Held) != 0 {
			return false, "held=" + itoa(len(st.Held))
		}
		return slices.Equal(st.Sold, wantSold), "sold " + itoa(len(st.Sold)) + " want " + itoa(len(wantSold))
	})
	availMatchesDump(t, s, ev)
}

// availMatchesDump checks that Availability reports, per section, exactly the
// seats the dump shows as neither sold nor held.
func availMatchesDump(t *testing.T, s store.Store, ev *catalog.Event) {
	t.Helper()
	eventually(t, "availability matches dump", func() (bool, string) {
		st, err := s.Dump(ctx, ev.ID)
		if err != nil {
			return false, err.Error()
		}
		want := map[catalog.SectionID]int{}
		for i := range ev.Sections {
			want[ev.Sections[i].ID] = ev.Sections[i].Size()
		}
		for _, set := range [][]catalog.SeatIdx{st.Sold, st.Held} {
			for _, seat := range set {
				want[ev.SectionOf(seat).ID]--
			}
		}
		av, err := s.Availability(ctx, ev.ID)
		if err != nil {
			return false, err.Error()
		}
		for _, c := range av {
			if c.Free != want[c.Section] {
				return false, "section " + itoa(int(c.Section)) + " free " + itoa(c.Free) + " want " + itoa(want[c.Section])
			}
		}
		return true, ""
	})
}

func itoa(n int) string { return strconv.Itoa(n) }
