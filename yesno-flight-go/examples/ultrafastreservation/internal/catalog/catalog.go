// Package catalog generates the static, read-only part of the reservation
// domain: events, venues, sections and seats.
//
// The catalog is deterministic for a given Spec, and every backend holds it in
// memory. Only mutable state (holds, sales, expiry) lives in the database, so
// all backends start from the same footing.
//
// Seats are identified by a dense per-event index (SeatIdx). Every section owns
// a contiguous half-open range [Lo, Hi) of indices laid out row-major, row 0
// first, so within a section a lower index is a better seat. That ordering is
// what "best available" means everywhere in this project.
package catalog

import (
	"fmt"
	"math/rand/v2"
	"sort"
)

// EventID identifies an event. It must fit in 24 bits (yesno key layout).
type EventID uint32

// SectionID identifies a section within an event.
type SectionID uint16

// SeatIdx is a dense seat index within an event, below 2^32.
type SeatIdx uint32

// MaxEventID is the largest EventID the key layouts can encode.
const MaxEventID = 1<<24 - 1

// Section is a contiguous block of seats with a single price tier.
type Section struct {
	ID          SectionID `json:"id"`
	Name        string    `json:"name"`
	Tier        string    `json:"tier"`
	PriceCents  int       `json:"price_cents"`
	Rows        int       `json:"rows"`
	SeatsPerRow int       `json:"seats_per_row"`
	Lo          SeatIdx   `json:"lo"` // inclusive
	Hi          SeatIdx   `json:"hi"` // exclusive
}

// Size returns the number of seats in the section.
func (s *Section) Size() int { return int(s.Hi - s.Lo) }

// Seat returns the index of (row, seat) within the section.
func (s *Section) Seat(row, seat int) SeatIdx {
	return s.Lo + SeatIdx(row*s.SeatsPerRow+seat)
}

// Event is one show at one venue.
type Event struct {
	ID       EventID   `json:"id"`
	Name     string    `json:"name"`
	Venue    string    `json:"venue"`
	Sections []Section `json:"sections"`
	Capacity int       `json:"capacity"`
}

// SectionOf returns the section owning seat, or nil.
func (e *Event) SectionOf(seat SeatIdx) *Section {
	i := sort.Search(len(e.Sections), func(i int) bool { return e.Sections[i].Hi > seat })
	if i < len(e.Sections) && seat >= e.Sections[i].Lo {
		return &e.Sections[i]
	}
	return nil
}

// Section returns the section by ID, or nil.
func (e *Event) Section(id SectionID) *Section {
	if int(id) < len(e.Sections) && e.Sections[id].ID == id {
		return &e.Sections[id]
	}
	return nil
}

// Label renders a seat as "Section/Row/Seat".
func (e *Event) Label(seat SeatIdx) string {
	s := e.SectionOf(seat)
	if s == nil {
		return fmt.Sprintf("?%d", seat)
	}
	off := int(seat - s.Lo)
	return fmt.Sprintf("%s/R%d/S%d", s.Name, off/s.SeatsPerRow+1, off%s.SeatsPerRow+1)
}

// Catalog is the full set of events.
type Catalog struct {
	Events []*Event `json:"events"`
	byID   map[EventID]*Event
}

// Event looks up an event by ID.
func (c *Catalog) Event(id EventID) *Event { return c.byID[id] }

// TotalSeats sums capacity over all events.
func (c *Catalog) TotalSeats() int {
	n := 0
	for _, e := range c.Events {
		n += e.Capacity
	}
	return n
}

// EventSpec describes one event to generate.
type EventSpec struct {
	Name     string `json:"name"`
	Venue    string `json:"venue"`
	Capacity int    `json:"capacity"` // approximate; rounded to whole rows
}

// Spec describes a catalog.
type Spec struct {
	Seed   uint64      `json:"seed"`
	Events []EventSpec `json:"events"`
}

// DefaultSpec is five overlapping on-sales of different sizes.
func DefaultSpec() Spec {
	return Spec{Seed: 42, Events: []EventSpec{
		{Name: "Aurora Lights World Tour", Venue: "Harbor Arena", Capacity: 20_000},
		{Name: "The Midnight Static", Venue: "Riverside Hall", Capacity: 30_000},
		{Name: "Copper Sun Reunion", Venue: "North Field Stadium", Capacity: 60_000},
		{Name: "Velvet Engine", Venue: "Civic Dome", Capacity: 40_000},
		{Name: "Glass Pines Live", Venue: "Lakeside Bowl", Capacity: 50_000},
	}}
}

// SmallSpec is a tiny catalog for tests.
func SmallSpec() Spec {
	return Spec{Seed: 7, Events: []EventSpec{
		{Name: "Test Event A", Venue: "Test Hall", Capacity: 1_200},
		{Name: "Test Event B", Venue: "Test Hall", Capacity: 600},
	}}
}

var tiers = []struct {
	name  string
	price int
	share float64
}{
	{"Floor", 18_500, 0.10},
	{"Lower Bowl", 12_000, 0.30},
	{"Club", 9_500, 0.15},
	{"Upper Bowl", 6_500, 0.35},
	{"Balcony", 4_000, 0.10},
}

// Generate builds a deterministic catalog from spec.
func Generate(spec Spec) (*Catalog, error) {
	if len(spec.Events) == 0 {
		return nil, fmt.Errorf("catalog: no events")
	}
	if len(spec.Events) > MaxEventID {
		return nil, fmt.Errorf("catalog: too many events")
	}
	rng := rand.New(rand.NewPCG(spec.Seed, spec.Seed^0x9e3779b97f4a7c15))
	c := &Catalog{byID: map[EventID]*Event{}}
	for i, es := range spec.Events {
		if es.Capacity <= 0 {
			return nil, fmt.Errorf("catalog: event %q has no capacity", es.Name)
		}
		ev := &Event{ID: EventID(i + 1), Name: es.Name, Venue: es.Venue}
		var next SeatIdx
		for _, t := range tiers {
			target := int(float64(es.Capacity) * t.share)
			if target < 1 {
				target = 1
			}
			// Split each tier into sections of roughly 500-2500 seats.
			nsec := max(1, target/1500)
			per := target / nsec
			for k := 0; k < nsec; k++ {
				seatsPerRow := 20 + rng.IntN(21) // 20..40
				rows := max(1, per/seatsPerRow)
				sec := Section{
					ID:          SectionID(len(ev.Sections)),
					Name:        fmt.Sprintf("%s %c", t.name, 'A'+rune(k%26)),
					Tier:        t.name,
					PriceCents:  t.price,
					Rows:        rows,
					SeatsPerRow: seatsPerRow,
					Lo:          next,
				}
				next += SeatIdx(rows * seatsPerRow)
				sec.Hi = next
				ev.Sections = append(ev.Sections, sec)
			}
		}
		ev.Capacity = int(next)
		c.Events = append(c.Events, ev)
		c.byID[ev.ID] = ev
	}
	return c, nil
}

// MustGenerate is Generate that panics on error.
func MustGenerate(spec Spec) *Catalog {
	c, err := Generate(spec)
	if err != nil {
		panic(err)
	}
	return c
}

// Reindex rebuilds lookup tables, e.g. after JSON decoding.
func (c *Catalog) Reindex() {
	c.byID = make(map[EventID]*Event, len(c.Events))
	for _, e := range c.Events {
		c.byID[e.ID] = e
	}
}
