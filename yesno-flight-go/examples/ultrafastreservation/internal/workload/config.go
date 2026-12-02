// Package workload drives a store.Store with an open-loop, multi-event on-sale
// spike and verifies the outcome.
package workload

import (
	"fmt"
	"math"
	"time"

	"ultrafastreservation/internal/catalog"
)

// EventLoad is one event's arrival-rate profile (sessions per second).
//
//	rate(t) = 0                                     t < OnsaleAt
//	        = base + (peak-base)·(t-on)/ramp        during the ramp
//	        = base + (peak-base)·exp(-(t-on-ramp)/decay)   afterwards (decay 0: stay at peak)
type EventLoad struct {
	Event    catalog.EventID `json:"event"`
	OnsaleAt time.Duration   `json:"onsale_at"`
	BaseRate float64         `json:"base_rate"`
	PeakRate float64         `json:"peak_rate"`
	Ramp     time.Duration   `json:"ramp"`
	Decay    time.Duration   `json:"decay"`
}

// Rate is the arrival rate at offset t from the run start.
func (l EventLoad) Rate(t time.Duration) float64 {
	if t < l.OnsaleAt {
		return 0
	}
	dt := t - l.OnsaleAt
	span := l.PeakRate - l.BaseRate
	if l.Ramp > 0 && dt < l.Ramp {
		return l.BaseRate + span*float64(dt)/float64(l.Ramp)
	}
	if l.Decay <= 0 {
		return l.PeakRate
	}
	return l.BaseRate + span*math.Exp(-float64(dt-l.Ramp)/float64(l.Decay))
}

// Config is a complete workload description. It is written verbatim into the
// results so a run can be reproduced.
type Config struct {
	Scenario string        `json:"scenario"`
	Seed     uint64        `json:"seed"`
	Duration time.Duration `json:"duration"` // arrival phase
	Events   []EventLoad   `json:"events"`

	// Session mix (normalized).
	PBrowse float64 `json:"p_browse"` // availability only
	PBest   float64 `json:"p_best"`   // best-available hold
	PPick   float64 `json:"p_pick"`   // pick-specific hold

	// After a successful hold.
	PAbandon float64 `json:"p_abandon"` // walk away; the sweeper expires it
	PRelease float64 `json:"p_release"` // explicitly release
	// The rest confirm after a think time.
	ThinkMin time.Duration `json:"think_min"`
	ThinkMax time.Duration `json:"think_max"`
	TTL      time.Duration `json:"ttl"`

	// QtyWeights[i] is the relative weight of ordering i+1 seats.
	QtyWeights []float64 `json:"qty_weights"`
	// Popularity skew (Zipf s > 1) over sections (front first) and rows.
	SectionSkew float64 `json:"section_skew"`
	RowSkew     float64 `json:"row_skew"`
	// FrontRows, if > 0, restricts pick-specific to the first N rows (hot seats).
	FrontRows int `json:"front_rows"`
	// UserRetries: a refused user tries again this many times with new seats.
	UserRetries int `json:"user_retries"`
	// BrowseFirst: probability a holding session checks availability first.
	BrowseFirst float64 `json:"browse_first"`

	MaxInflight    int           `json:"max_inflight"`
	RequestTimeout time.Duration `json:"request_timeout"`
	SweepInterval  time.Duration `json:"sweep_interval"`
}

// Scenarios lists the built-in scenario names.
var Scenarios = []string{"onsale-spike", "hot-seat", "sustained", "sellout-race"}

// Scenario returns a named configuration for cat. peak is the per-event peak
// session rate; duration the arrival phase.
func Scenario(name string, cat *catalog.Catalog, peak float64, duration time.Duration) (Config, error) {
	c := Config{
		Scenario: name, Seed: 1, Duration: duration,
		PBrowse: 0.10, PBest: 0.55, PPick: 0.35,
		PAbandon: 0.20, PRelease: 0.05,
		ThinkMin: 500 * time.Millisecond, ThinkMax: 3 * time.Second,
		TTL:         15 * time.Second,
		QtyWeights:  []float64{15, 40, 15, 20, 5, 5},
		SectionSkew: 1.3, RowSkew: 1.2,
		UserRetries: 2, BrowseFirst: 0.3,
		MaxInflight: 100_000, RequestTimeout: 30 * time.Second,
		SweepInterval: 500 * time.Millisecond,
	}
	if duration <= 0 {
		c.Duration = 60 * time.Second
	}
	evs := cat.Events
	switch name {
	case "onsale-spike":
		// Staggered on-sales whose spikes overlap.
		stagger := c.Duration / time.Duration(2*len(evs))
		for i, e := range evs {
			c.Events = append(c.Events, EventLoad{
				Event: e.ID, OnsaleAt: time.Duration(i) * stagger,
				BaseRate: peak * 0.05, PeakRate: peak,
				Ramp: 2 * time.Second, Decay: c.Duration / 4,
			})
		}
	case "hot-seat":
		// Everyone wants the front rows of every event, all at once.
		c.PBrowse, c.PBest, c.PPick = 0.05, 0.15, 0.80
		c.FrontRows = 3
		c.SectionSkew = 2.0
		for _, e := range evs {
			c.Events = append(c.Events, EventLoad{Event: e.ID, BaseRate: peak, PeakRate: peak})
		}
	case "sustained":
		for _, e := range evs {
			c.Events = append(c.Events, EventLoad{Event: e.ID, BaseRate: peak, PeakRate: peak})
		}
	case "sellout-race":
		// Everything on sale at t=0, nobody abandons: how fast does it sell out?
		c.PBrowse, c.PBest, c.PPick = 0.0, 0.7, 0.3
		c.PAbandon, c.PRelease = 0, 0
		c.ThinkMin, c.ThinkMax = 100*time.Millisecond, 500*time.Millisecond
		c.BrowseFirst = 0
		for _, e := range evs {
			c.Events = append(c.Events, EventLoad{Event: e.ID, BaseRate: peak, PeakRate: peak, Ramp: time.Second})
		}
	default:
		return c, fmt.Errorf("unknown scenario %q (want one of %v)", name, Scenarios)
	}
	return c, nil
}
