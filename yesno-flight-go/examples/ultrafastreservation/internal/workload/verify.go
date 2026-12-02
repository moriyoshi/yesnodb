package workload

import (
	"context"
	"fmt"
	"slices"
	"time"

	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

// EventCheck is the verification result for one event.
type EventCheck struct {
	Event      catalog.EventID `json:"event"`
	Capacity   int             `json:"capacity"`
	LedgerSold int             `json:"ledger_sold"`
	DBSold     int             `json:"db_sold"`
	DBHeld     int             `json:"db_held"`
	Unknown    int             `json:"unknown"`
	Oversold   int             `json:"oversold"`   // seats confirmed to two buyers
	Phantom    int             `json:"phantom"`    // sold in DB, never confirmed to anyone
	Lost       int             `json:"lost"`       // confirmed to a buyer, not sold in DB
	StuckHeld  int             `json:"stuck_held"` // still held after every hold expired
	// AvailOff counts sections whose Availability disagrees with the dump.
	AvailOff int `json:"avail_off,omitempty"`
}

// Verification is the overall verdict.
type Verification struct {
	OK       bool         `json:"ok"`
	Problems []string     `json:"problems,omitempty"`
	Events   []EventCheck `json:"events"`
}

// Verify compares the ledger with the store after Drain:
//   - no seat was confirmed to two buyers (no overselling);
//   - every confirmed seat is sold in the database, and nothing else is
//     (seats whose confirm outcome is unknown may go either way);
//   - nothing is still held, since every hold has expired and been swept;
//   - Availability reports, per section, the seats neither sold nor held.
func Verify(ctx context.Context, st store.Store, cat *catalog.Catalog, l *Ledger) Verification {
	v := Verification{OK: true}
	l.mu.Lock()
	defer l.mu.Unlock()
	for _, p := range l.doubles {
		v.Problems = append(v.Problems, "oversold: "+p)
	}
	for _, ev := range cat.Events {
		c := EventCheck{Event: ev.ID, Capacity: ev.Capacity}
		owned := l.owner[ev.ID]
		c.LedgerSold = len(owned)
		unknown := map[catalog.SeatIdx]bool{}
		for _, s := range l.unknown[ev.ID] {
			unknown[s] = true
		}
		c.Unknown = len(unknown)
		dump, err := st.Dump(ctx, ev.ID)
		if err != nil {
			v.Problems = append(v.Problems, fmt.Sprintf("event %d: dump: %v", ev.ID, err))
			v.Events = append(v.Events, c)
			continue
		}
		c.DBSold, c.DBHeld = len(dump.Sold), len(dump.Held)
		c.StuckHeld = len(dump.Held)
		sold := map[catalog.SeatIdx]bool{}
		for _, s := range dump.Sold {
			sold[s] = true
			if _, ok := owned[s]; !ok && !unknown[s] {
				c.Phantom++
			}
		}
		for s := range owned {
			if !sold[s] {
				c.Lost++
			}
		}
		if len(dump.Sold) > ev.Capacity || !slices.IsSorted(dump.Sold) {
			v.Problems = append(v.Problems, fmt.Sprintf("event %d: malformed sold set", ev.ID))
		}
		v.Events = append(v.Events, c)
		if c.Phantom > 0 {
			v.Problems = append(v.Problems, fmt.Sprintf("event %d: %d seats sold that no buyer was told about", ev.ID, c.Phantom))
		}
		if c.Lost > 0 {
			v.Problems = append(v.Problems, fmt.Sprintf("event %d: %d confirmed seats are not sold in the database", ev.ID, c.Lost))
		}
		if c.StuckHeld > 0 {
			v.Problems = append(v.Problems, fmt.Sprintf("event %d: %d seats still held after all holds expired", ev.ID, c.StuckHeld))
		}
		if p := checkAvailability(ctx, st, ev, dump, &c); p != "" {
			v.Events[len(v.Events)-1] = c
			v.Problems = append(v.Problems, p)
		}
	}
	// Attribute ledger doubles to events.
	for _, p := range l.doubles {
		var evID catalog.EventID
		if _, err := fmt.Sscanf(p, "event %d", &evID); err == nil {
			for i := range v.Events {
				if v.Events[i].Event == evID {
					v.Events[i].Oversold++
				}
			}
		}
	}
	v.OK = len(v.Problems) == 0
	return v
}

// checkAvailability compares Availability with the free seats implied by the
// dump. Reads may lag a moment behind the last commit on some backends, so a
// mismatch is re-read a few times before it counts.
func checkAvailability(ctx context.Context, st store.Store, ev *catalog.Event, dump store.EventState, c *EventCheck) string {
	want := map[catalog.SectionID]int{}
	for i := range ev.Sections {
		want[ev.Sections[i].ID] = ev.Sections[i].Size()
	}
	for _, set := range [][]catalog.SeatIdx{dump.Sold, dump.Held} {
		for _, s := range set {
			if sec := ev.SectionOf(s); sec != nil {
				want[sec.ID]--
			}
		}
	}
	var msg string
	for attempt := 0; attempt < 5; attempt++ {
		if attempt > 0 {
			time.Sleep(200 * time.Millisecond)
		}
		got, err := st.Availability(ctx, ev.ID)
		if err != nil {
			msg = fmt.Sprintf("event %d: availability: %v", ev.ID, err)
			continue
		}
		off, first := 0, ""
		for _, sc := range got {
			if sc.Free != want[sc.Section] {
				if off == 0 {
					first = fmt.Sprintf("section %d reports %d free, %d expected", sc.Section, sc.Free, want[sc.Section])
				}
				off++
			}
		}
		if off == 0 {
			c.AvailOff = 0
			return ""
		}
		c.AvailOff = off
		msg = fmt.Sprintf("event %d: availability disagrees in %d sections (%s)", ev.ID, off, first)
	}
	return msg
}
