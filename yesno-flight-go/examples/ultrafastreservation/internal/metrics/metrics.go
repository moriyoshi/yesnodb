// Package metrics records per-operation latency and outcomes, overall and
// per second, and renders them as the JSON consumed by cmd/report.
package metrics

import (
	"sort"
	"sync"
	"time"

	"github.com/HdrHistogram/hdrhistogram-go"
)

// Outcome classifies a completed operation.
type Outcome int

const (
	OK       Outcome = iota
	Conflict         // seat taken, sold out, hold expired: correct refusals
	Error            // transport/backend failures, timeouts
)

const (
	minUs = 1
	maxUs = 120_000_000 // 2 minutes
)

type window struct {
	ok, conflict, errs int64
	h                  *hdrhistogram.Histogram
}

type opRec struct {
	mu       sync.Mutex
	all      *hdrhistogram.Histogram
	ok       int64
	conflict int64
	errs     int64
	windows  map[int]*window
}

// Recorder is safe for concurrent use.
type Recorder struct {
	start time.Time
	mu    sync.RWMutex
	ops   map[string]*opRec

	cmu     sync.Mutex
	counter map[string]map[int]int64 // name -> second -> delta
}

// New starts a recorder whose second 0 is start.
func New(start time.Time) *Recorder {
	return &Recorder{start: start, ops: map[string]*opRec{}, counter: map[string]map[int]int64{}}
}

// Start returns the recorder's time origin.
func (r *Recorder) Start() time.Time { return r.start }

func (r *Recorder) op(name string) *opRec {
	r.mu.RLock()
	o := r.ops[name]
	r.mu.RUnlock()
	if o != nil {
		return o
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if o = r.ops[name]; o == nil {
		o = &opRec{all: hdrhistogram.New(minUs, maxUs, 3), windows: map[int]*window{}}
		r.ops[name] = o
	}
	return o
}

// Record logs one operation that started at began and took d.
func (r *Recorder) Record(name string, began time.Time, d time.Duration, out Outcome) {
	us := max(d.Microseconds(), minUs)
	sec := int(began.Sub(r.start) / time.Second)
	if sec < 0 {
		sec = 0
	}
	o := r.op(name)
	o.mu.Lock()
	_ = o.all.RecordValue(min(us, maxUs))
	w := o.windows[sec]
	if w == nil {
		w = &window{h: hdrhistogram.New(minUs, maxUs, 2)}
		o.windows[sec] = w
	}
	_ = w.h.RecordValue(min(us, maxUs))
	switch out {
	case OK:
		o.ok++
		w.ok++
	case Conflict:
		o.conflict++
		w.conflict++
	default:
		o.errs++
		w.errs++
	}
	o.mu.Unlock()
}

// Add bumps a named counter (e.g. "sold/3") in the current second.
func (r *Recorder) Add(name string, at time.Time, delta int64) {
	sec := max(int(at.Sub(r.start)/time.Second), 0)
	r.cmu.Lock()
	m := r.counter[name]
	if m == nil {
		m = map[int]int64{}
		r.counter[name] = m
	}
	m[sec] += delta
	r.cmu.Unlock()
}

// Latency summarizes a histogram in microseconds.
type Latency struct {
	Count int64   `json:"count"`
	Mean  float64 `json:"mean"`
	P50   int64   `json:"p50"`
	P90   int64   `json:"p90"`
	P99   int64   `json:"p99"`
	P999  int64   `json:"p999"`
	Max   int64   `json:"max"`
}

func summarize(h *hdrhistogram.Histogram) Latency {
	return Latency{
		Count: h.TotalCount(), Mean: h.Mean(),
		P50: h.ValueAtQuantile(50), P90: h.ValueAtQuantile(90), P99: h.ValueAtQuantile(99),
		P999: h.ValueAtQuantile(99.9), Max: h.Max(),
	}
}

// OpSummary is the whole-run view of one operation.
type OpSummary struct {
	OK       int64   `json:"ok"`
	Conflict int64   `json:"conflict"`
	Error    int64   `json:"error"`
	Latency  Latency `json:"latency_us"`
}

// OpWindow is one second of one operation.
type OpWindow struct {
	OK       int64 `json:"ok"`
	Conflict int64 `json:"conflict"`
	Error    int64 `json:"error"`
	P50      int64 `json:"p50_us"`
	P99      int64 `json:"p99_us"`
}

// Second is one row of the timeline.
type Second struct {
	T        int                 `json:"t"`
	Ops      map[string]OpWindow `json:"ops"`
	Counters map[string]int64    `json:"counters,omitempty"` // per-second deltas
}

// Snapshot renders everything recorded so far.
func (r *Recorder) Snapshot() (map[string]OpSummary, []Second) {
	r.mu.RLock()
	defer r.mu.RUnlock()
	sum := map[string]OpSummary{}
	secs := map[int]*Second{}
	get := func(t int) *Second {
		s := secs[t]
		if s == nil {
			s = &Second{T: t, Ops: map[string]OpWindow{}}
			secs[t] = s
		}
		return s
	}
	for name, o := range r.ops {
		o.mu.Lock()
		sum[name] = OpSummary{OK: o.ok, Conflict: o.conflict, Error: o.errs, Latency: summarize(o.all)}
		for t, w := range o.windows {
			get(t).Ops[name] = OpWindow{
				OK: w.ok, Conflict: w.conflict, Error: w.errs,
				P50: w.h.ValueAtQuantile(50), P99: w.h.ValueAtQuantile(99),
			}
		}
		o.mu.Unlock()
	}
	r.cmu.Lock()
	for name, m := range r.counter {
		for t, v := range m {
			s := get(t)
			if s.Counters == nil {
				s.Counters = map[string]int64{}
			}
			s.Counters[name] += v
		}
	}
	r.cmu.Unlock()
	last := -1
	for t := range secs {
		last = max(last, t)
	}
	out := make([]Second, 0, last+1)
	for t := 0; t <= last; t++ {
		if s := secs[t]; s != nil {
			out = append(out, *s)
		} else {
			out = append(out, Second{T: t, Ops: map[string]OpWindow{}})
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].T < out[j].T })
	return sum, out
}
