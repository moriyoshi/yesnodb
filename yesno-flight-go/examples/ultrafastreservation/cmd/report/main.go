// Command report renders spike result files into a self-contained HTML report
// (inline SVG, no external assets) and a Markdown summary.
//
//	report -o results/report.html results/*.json
package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"html"
	"html/template"
	"math"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

// Result mirrors cmd/spike's output (only the fields the report reads).
type Result struct {
	Backend   string            `json:"backend"`
	Mode      string            `json:"mode"`
	Label     string            `json:"label"`
	Started   time.Time         `json:"started"`
	WallSecs  float64           `json:"wall_secs"`
	Config    json.RawMessage   `json:"config"`
	Catalog   []EventInfo       `json:"catalog"`
	StoreInfo map[string]string `json:"store_info"`
	Host      map[string]string `json:"host"`
	Ops       map[string]OpSum  `json:"ops"`
	Timeline  []Second          `json:"timeline"`
	Arrivals  struct {
		Arrivals int64 `json:"arrivals"`
		Dropped  int64 `json:"dropped"`
	} `json:"arrivals"`
	Retries   uint64 `json:"retries"`
	Verify    Verify `json:"verify"`
	Resources []struct {
		T      float64 `json:"t"`
		CPUPct float64 `json:"cpu_pct"`
		MemMiB float64 `json:"mem_mib"`
	} `json:"resources"`
	ResTarget string `json:"resources_target"`

	scenario string
	cfg      map[string]any
}

type EventInfo struct {
	ID       int    `json:"id"`
	Name     string `json:"name"`
	Venue    string `json:"venue"`
	Capacity int    `json:"capacity"`
	Sections int    `json:"sections"`
}

type OpSum struct {
	OK       int64 `json:"ok"`
	Conflict int64 `json:"conflict"`
	Error    int64 `json:"error"`
	Latency  struct {
		Count int64   `json:"count"`
		Mean  float64 `json:"mean"`
		P50   int64   `json:"p50"`
		P90   int64   `json:"p90"`
		P99   int64   `json:"p99"`
		P999  int64   `json:"p999"`
		Max   int64   `json:"max"`
	} `json:"latency_us"`
}

type Second struct {
	T   int `json:"t"`
	Ops map[string]struct {
		OK       int64 `json:"ok"`
		Conflict int64 `json:"conflict"`
		Error    int64 `json:"error"`
		P50      int64 `json:"p50_us"`
		P99      int64 `json:"p99_us"`
	} `json:"ops"`
	Counters map[string]int64 `json:"counters"`
}

type Verify struct {
	OK       bool     `json:"ok"`
	Problems []string `json:"problems"`
	Events   []struct {
		Event      int `json:"event"`
		Capacity   int `json:"capacity"`
		LedgerSold int `json:"ledger_sold"`
		DBSold     int `json:"db_sold"`
		DBHeld     int `json:"db_held"`
		Unknown    int `json:"unknown"`
		Oversold   int `json:"oversold"`
		Phantom    int `json:"phantom"`
		Lost       int `json:"lost"`
		StuckHeld  int `json:"stuck_held"`
	} `json:"events"`
}

// Backends in fixed palette order: color follows the backend, never rank.
var backendOrder = []string{"yesno", "postgres", "mysql", "sqlite"}

func slot(b string) int {
	for i, n := range backendOrder {
		if n == b {
			return i + 1
		}
	}
	return 5
}

var displayName = map[string]string{"yesno": "yesnodb", "postgres": "PostgreSQL", "mysql": "MySQL", "sqlite": "SQLite"}

func name(b string) string {
	if n, ok := displayName[b]; ok {
		return n
	}
	return b
}

var holdOps = []string{"hold_best", "hold_pick"}
var allOps = []string{"hold_best", "hold_pick", "confirm", "release", "browse", "sweep"}
var opLabel = map[string]string{
	"hold_best": "Hold best-available", "hold_pick": "Hold picked seats", "confirm": "Confirm",
	"release": "Release", "browse": "Availability", "sweep": "Expiry sweep",
}

func main() {
	out := flag.String("o", "results/report.html", "output HTML path (summary.md is written beside it)")
	title := flag.String("title", "Seat reservation benchmark", "report title")
	flag.Parse()
	var files []string
	for _, a := range flag.Args() {
		if st, err := os.Stat(a); err == nil && st.IsDir() {
			m, _ := filepath.Glob(filepath.Join(a, "*.json"))
			files = append(files, m...)
		} else {
			files = append(files, a)
		}
	}
	if len(files) == 0 {
		fmt.Fprintln(os.Stderr, "usage: report [-o out.html] results/*.json")
		os.Exit(2)
	}
	var results []*Result
	for _, f := range files {
		b, err := os.ReadFile(f)
		if err != nil {
			fatal(err)
		}
		r := &Result{}
		if err := json.Unmarshal(b, r); err != nil || r.Backend == "" {
			fmt.Fprintf(os.Stderr, "skipping %s: not a spike result\n", f)
			continue
		}
		_ = json.Unmarshal(r.Config, &r.cfg)
		r.scenario, _ = r.cfg["scenario"].(string)
		results = append(results, r)
	}
	groups := map[string][]*Result{}
	var keys []string
	for _, r := range results {
		k := fmt.Sprintf("%s · %v sessions/s per event · %s", r.scenario, peakRate(r.cfg), r.Mode)
		if _, ok := groups[k]; !ok {
			keys = append(keys, k)
		}
		groups[k] = append(groups[k], r)
	}
	sort.Slice(keys, func(i, j int) bool { // numeric peak order within a scenario
		gi, gj := groups[keys[i]][0], groups[keys[j]][0]
		if gi.scenario != gj.scenario {
			return gi.scenario < gj.scenario
		}
		pi, _ := peakRate(gi.cfg).(float64)
		pj, _ := peakRate(gj.cfg).(float64)
		if pi != pj {
			return pi < pj
		}
		return keys[i] < keys[j]
	})
	var sections []template.HTML
	var md strings.Builder
	fmt.Fprintf(&md, "# %s\n\n", *title)
	// Capacity sweeps first: one section per scenario and mode that was run
	// at two or more peak rates.
	sweeps := map[string][]*Result{}
	var sweepKeys []string
	for _, r := range results {
		k := r.scenario + " · " + r.Mode
		if _, ok := sweeps[k]; !ok {
			sweepKeys = append(sweepKeys, k)
		}
		sweeps[k] = append(sweeps[k], r)
	}
	sort.Strings(sweepKeys)
	for _, k := range sweepKeys {
		peaks := map[float64]bool{}
		for _, r := range sweeps[k] {
			p, _ := peakRate(r.cfg).(float64)
			peaks[p] = true
		}
		if len(peaks) >= 2 {
			sections = append(sections, renderCapacity(k, sweeps[k], &md))
		}
	}
	for _, k := range keys {
		g := groups[k]
		sort.Slice(g, func(i, j int) bool { return slot(g[i].Backend) < slot(g[j].Backend) })
		sections = append(sections, renderGroup(k, g, &md))
	}
	if err := os.MkdirAll(filepath.Dir(*out), 0o755); err != nil {
		fatal(err)
	}
	f, err := os.Create(*out)
	if err != nil {
		fatal(err)
	}
	defer f.Close()
	err = page.Execute(f, map[string]any{"Title": *title, "Sections": sections, "Against": against(results), "Generated": time.Now().Format(time.RFC1123)})
	if err != nil {
		fatal(err)
	}
	mdPath := filepath.Join(filepath.Dir(*out), "summary.md")
	if err := os.WriteFile(mdPath, []byte(md.String()), 0o644); err != nil {
		fatal(err)
	}
	fmt.Println("wrote", *out, "and", mdPath)
}

func fatal(err error) {
	fmt.Fprintln(os.Stderr, err)
	os.Exit(1)
}

// ------------------------------------------------------------------ metrics

func sumOps(r *Result, ops []string) (ok, conflict, errs int64) {
	for _, o := range ops {
		s := r.Ops[o]
		ok += s.OK
		conflict += s.Conflict
		errs += s.Error
	}
	return
}

func totalSold(r *Result) int {
	n := 0
	for _, e := range r.Verify.Events {
		n += e.DBSold
	}
	return n
}

func oversold(r *Result) int {
	n := 0
	for _, e := range r.Verify.Events {
		n += e.Oversold
	}
	return n
}

func capacity(r *Result) int {
	n := 0
	for _, e := range r.Catalog {
		n += e.Capacity
	}
	return n
}

// series extracts one value per second.
func series(r *Result, f func(Second) float64) []pt {
	out := make([]pt, 0, len(r.Timeline))
	for _, s := range r.Timeline {
		out = append(out, pt{float64(s.T), f(s)})
	}
	return out
}

func counterPrefix(s Second, prefix string) int64 {
	var n int64
	for k, v := range s.Counters {
		if strings.HasPrefix(k, prefix) {
			n += v
		}
	}
	return n
}

func peak(p []pt) float64 {
	m := 0.0
	for _, v := range p {
		m = math.Max(m, v.y)
	}
	return m
}

func fmtUs(us int64) string {
	d := time.Duration(us) * time.Microsecond
	switch {
	case d >= 10*time.Second:
		return fmt.Sprintf("%.0f s", d.Seconds())
	case d >= time.Second:
		return fmt.Sprintf("%.1f s", d.Seconds())
	case d >= 10*time.Millisecond:
		return fmt.Sprintf("%.0f ms", float64(d)/1e6)
	case d >= time.Millisecond:
		return fmt.Sprintf("%.1f ms", float64(d)/1e6)
	}
	return fmt.Sprintf("%d µs", us)
}

func fmtN(v float64) string {
	switch {
	case v >= 1e6:
		return fmt.Sprintf("%.1fM", v/1e6)
	case v >= 1e4:
		return fmt.Sprintf("%.0fk", v/1e3)
	case v >= 1e3:
		return fmt.Sprintf("%.1fk", v/1e3)
	}
	return fmt.Sprintf("%.0f", v)
}

// ------------------------------------------------------------------ group

func renderGroup(title string, g []*Result, md *strings.Builder) template.HTML {
	var b strings.Builder
	id := strings.NewReplacer(" ", "", "·", "-").Replace(title)
	fmt.Fprintf(&b, `<section id="%s"><h2>%s</h2>`, html.EscapeString(id), html.EscapeString(title))
	if len(g) > 0 {
		c := g[0].cfg
		fmt.Fprintf(&b, `<p class="lede">%d events, %s seats. Peak arrival rate %v sessions/s per event; arrival phase %s; hold TTL %s. Every backend fsyncs every commit.</p>`,
			len(g[0].Catalog), fmtN(float64(capacity(g[0]))), peakRate(c), durStr(c["duration"]), durStr(c["ttl"]))
	}

	// Summary table.
	fmt.Fprintf(md, "## %s\n\n| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |\n|---|---|---|---|---|---|---|---|---|---|\n", title)
	b.WriteString(`<div class="table-wrap"><table><thead><tr><th>Backend</th><th class="num">Sessions</th><th class="num">Holds ok</th><th class="num">Holds/s peak</th><th class="num">Seats sold</th><th class="num">Hold p50</th><th class="num">Hold p99</th><th class="num">Confirm p99</th><th class="num">Errors</th><th class="num">Retries</th><th class="num">Oversold</th><th>Verified</th></tr></thead><tbody>`)
	for _, r := range g {
		ok, _, errs := sumOps(r, allOps)
		_ = ok
		hok, _, _ := sumOps(r, holdOps)
		hp := peak(series(r, func(s Second) float64 { return float64(s.Ops["hold_best"].OK + s.Ops["hold_pick"].OK) }))
		hb, hpk := r.Ops["hold_best"].Latency, r.Ops["hold_pick"].Latency
		p50 := max(hb.P50, hpk.P50)
		p99 := max(hb.P99, hpk.P99)
		verdict := `<span class="status good">passed</span>`
		mdv := "yes"
		if !r.Verify.OK {
			verdict = `<span class="status bad">failed</span>`
			mdv = "no: " + strings.Join(r.Verify.Problems, "; ")
		}
		fmt.Fprintf(&b, `<tr><td><span class="key s%d"></span>%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%d</td><td class="num">%d</td><td>%s</td></tr>`,
			slot(r.Backend), name(r.Backend), fmtN(float64(r.Arrivals.Arrivals)), fmtN(float64(hok)), fmtN(hp), fmtN(float64(totalSold(r))),
			fmtUs(p50), fmtUs(p99), fmtUs(r.Ops["confirm"].Latency.P99), fmtN(float64(errs)), r.Retries, oversold(r), verdict)
		fmt.Fprintf(md, "| %s | %d | %.0f | %d | %s | %s | %s | %d | %d | %s |\n", name(r.Backend), hok, hp, totalSold(r), fmtUs(p50), fmtUs(p99), fmtUs(r.Ops["confirm"].Latency.P99), errs, oversold(r), mdv)
	}
	b.WriteString(`</tbody></table></div>`)
	md.WriteString("\n")
	for _, r := range g {
		for _, p := range r.Verify.Problems {
			fmt.Fprintf(&b, `<p class="problem">%s: %s</p>`, name(r.Backend), html.EscapeString(p))
		}
	}

	b.WriteString(`<div class="charts">`)
	b.WriteString(lineChart("Successful holds per second", "holds/s", false, g, func(r *Result) []pt {
		return series(r, func(s Second) float64 { return float64(s.Ops["hold_best"].OK + s.Ops["hold_pick"].OK) })
	}))
	b.WriteString(lineChart("Seats sold (cumulative)", "seats", false, g, func(r *Result) []pt {
		acc := 0.0
		return series(r, func(s Second) float64 { acc += float64(counterPrefix(s, "sold/")); return acc })
	}))
	b.WriteString(lineChart("Hold latency p99 per second", "latency", true, g, func(r *Result) []pt {
		var out []pt
		for _, s := range r.Timeline {
			v := float64(max(s.Ops["hold_best"].P99, s.Ops["hold_pick"].P99))
			if v > 0 {
				out = append(out, pt{float64(s.T), v})
			}
		}
		return out
	}))
	b.WriteString(lineChart("Confirm latency p99 per second", "latency", true, g, func(r *Result) []pt {
		var out []pt
		for _, s := range r.Timeline {
			if v := float64(s.Ops["confirm"].P99); v > 0 {
				out = append(out, pt{float64(s.T), v})
			}
		}
		return out
	}))
	hasRes := false
	for _, r := range g {
		hasRes = hasRes || len(r.Resources) > 0
	}
	if hasRes {
		b.WriteString(lineChart("Database CPU (100% = one core)", "cpu", false, g, func(r *Result) []pt {
			var out []pt
			for _, s := range r.Resources {
				out = append(out, pt{s.T, s.CPUPct})
			}
			return out
		}))
	}
	b.WriteString(lineChart("Session arrivals per second (offered load)", "sessions/s", false, g, func(r *Result) []pt {
		return series(r, func(s Second) float64 { return float64(s.Counters["arrivals"]) })
	}))
	b.WriteString(`</div>`)

	b.WriteString(sellOutTable(g, md))
	b.WriteString(dotPlot(g))
	b.WriteString(latencyTable(g))
	b.WriteString(correctnessTable(g))
	b.WriteString(appendix(g))
	b.WriteString(`</section>`)
	return template.HTML(b.String())
}

// ---------------------------------------------------------------- capacity

// sustainedP99 is the latency bound under which a run counts as keeping up.
const sustainedP99 = 100 * time.Millisecond

func holdLatency(r *Result) (p50, p99 int64) {
	hb, hp := r.Ops["hold_best"].Latency, r.Ops["hold_pick"].Latency
	return max(hb.P50, hp.P50), max(hb.P99, hp.P99)
}

// keepsUp reports whether every hold and confirm p99 stayed under
// sustainedP99 with no errors and a clean verification.
func keepsUp(r *Result) bool {
	_, h99 := holdLatency(r)
	_, _, errs := sumOps(r, allOps)
	lim := sustainedP99.Microseconds()
	return r.Verify.OK && errs == 0 && h99 <= lim && r.Ops["confirm"].Latency.P99 <= lim
}

func renderCapacity(title string, rs []*Result, md *strings.Builder) template.HTML {
	byBackend := map[string][]*Result{}
	for _, r := range rs {
		byBackend[r.Backend] = append(byBackend[r.Backend], r)
	}
	var backends []*Result // one stand-in per backend, in palette order
	for b, list := range byBackend {
		sort.Slice(list, func(i, j int) bool {
			pi, _ := peakRate(list[i].cfg).(float64)
			pj, _ := peakRate(list[j].cfg).(float64)
			return pi < pj
		})
		backends = append(backends, &Result{Backend: b})
	}
	sort.Slice(backends, func(i, j int) bool { return slot(backends[i].Backend) < slot(backends[j].Backend) })
	pk := func(r *Result) float64 { p, _ := peakRate(r.cfg).(float64); return p }
	curve := func(f func(*Result) float64) func(*Result) []pt {
		return func(b *Result) []pt {
			var out []pt
			for _, r := range byBackend[b.Backend] {
				if v := f(r); v > 0 {
					out = append(out, pt{pk(r), v})
				}
			}
			return out
		}
	}
	maxPeak := 0.0
	for _, r := range rs {
		maxPeak = math.Max(maxPeak, pk(r))
	}
	ax := xAxis{tip: "%s sessions/s per event", markers: true, snap: maxPeak / 8}

	var b strings.Builder
	id := "capacity-" + strings.NewReplacer(" ", "", "·", "-").Replace(title)
	fmt.Fprintf(&b, `<section id="%s"><h2>Capacity: %s</h2>`, html.EscapeString(id), html.EscapeString(title))
	fmt.Fprintf(&b, `<p class="lede">The same workload at increasing peak arrival rates. A backend <em>keeps up</em> at a rate when every hold and confirm p99 stays under %s with no errors and a clean verification.</p>`, fmtUs(sustainedP99.Microseconds()))

	fmt.Fprintf(md, "## Capacity: %s\n\n| Backend | Highest rate kept up (sessions/s/event) |\n|---|---|\n", title)
	b.WriteString(`<div class="table-wrap"><table><thead><tr><th>Backend</th><th class="num">Highest rate kept up</th></tr></thead><tbody>`)
	for _, sb := range backends {
		best := "none tested"
		for _, r := range byBackend[sb.Backend] {
			if keepsUp(r) {
				best = fmt.Sprintf("%v", peakRate(r.cfg))
			}
		}
		fmt.Fprintf(&b, `<tr><td><span class="key s%d"></span>%s</td><td class="num">%s</td></tr>`, slot(sb.Backend), name(sb.Backend), best)
		fmt.Fprintf(md, "| %s | %s |\n", name(sb.Backend), best)
	}
	b.WriteString(`</tbody></table></div>`)
	md.WriteString("\n")

	b.WriteString(`<div class="charts">`)
	b.WriteString(lineChartX("Seats sold", "seats", false, ax, backends, curve(func(r *Result) float64 { return float64(totalSold(r)) })))
	b.WriteString(lineChartX("Hold latency p50", "latency", true, ax, backends, curve(func(r *Result) float64 { p, _ := holdLatency(r); return float64(p) })))
	b.WriteString(lineChartX("Hold latency p99", "latency", true, ax, backends, curve(func(r *Result) float64 { _, p := holdLatency(r); return float64(p) })))
	b.WriteString(lineChartX("Confirm latency p99", "latency", true, ax, backends, curve(func(r *Result) float64 { return float64(r.Ops["confirm"].Latency.P99) })))
	b.WriteString(`</div>`)

	fmt.Fprintf(md, "| Backend | Peak | Seats sold | Hold p50 | Hold p99 | Confirm p50 | Confirm p99 | Errors | Kept up | Verified |\n|---|---|---|---|---|---|---|---|---|---|\n")
	b.WriteString(`<div class="table-wrap"><table><thead><tr><th>Backend</th><th class="num">Peak</th><th class="num">Seats sold</th><th class="num">Hold p50</th><th class="num">Hold p99</th><th class="num">Confirm p50</th><th class="num">Confirm p99</th><th class="num">Errors</th><th>Kept up</th><th>Verified</th></tr></thead><tbody>`)
	for _, sb := range backends {
		for _, r := range byBackend[sb.Backend] {
			h50, h99 := holdLatency(r)
			c := r.Ops["confirm"].Latency
			_, _, errs := sumOps(r, allOps)
			ku, kmd := `<span class="status good">yes</span>`, "yes"
			if !keepsUp(r) {
				ku, kmd = `<span class="muted">no</span>`, "–"
			}
			vf, vmd := `<span class="status good">passed</span>`, "yes"
			if !r.Verify.OK {
				vf, vmd = `<span class="status bad">failed</span>`, "no"
			}
			fmt.Fprintf(&b, `<tr><td><span class="key s%d"></span>%s</td><td class="num">%v</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td>%s</td><td>%s</td></tr>`,
				slot(r.Backend), name(r.Backend), peakRate(r.cfg), fmtN(float64(totalSold(r))), fmtUs(h50), fmtUs(h99), fmtUs(c.P50), fmtUs(c.P99), fmtN(float64(errs)), ku, vf)
			fmt.Fprintf(md, "| %s | %v | %d | %s | %s | %s | %s | %d | %s | %s |\n", name(r.Backend), peakRate(r.cfg), totalSold(r), fmtUs(h50), fmtUs(h99), fmtUs(c.P50), fmtUs(c.P99), errs, kmd, vmd)
		}
	}
	b.WriteString(`</tbody></table></div></section>`)
	md.WriteString("\n")
	return template.HTML(b.String())
}

func peakRate(c map[string]any) any {
	evs, _ := c["events"].([]any)
	m := 0.0
	for _, e := range evs {
		if em, ok := e.(map[string]any); ok {
			if v, ok := em["peak_rate"].(float64); ok {
				m = math.Max(m, v)
			}
		}
	}
	return m
}

func durStr(v any) string {
	if f, ok := v.(float64); ok {
		return time.Duration(f).String()
	}
	return fmt.Sprint(v)
}

// ------------------------------------------------------------------ charts

type pt struct{ x, y float64 }

const (
	cw, ch           = 560, 260
	padL, padR       = 56, 92
	padT, padB       = 16, 34
	plotW, plotH     = cw - padL - padR, ch - padT - padB
	tooltipMaxPoints = 2000
)

func niceMax(v float64) float64 {
	if v <= 0 {
		return 1
	}
	e := math.Pow(10, math.Floor(math.Log10(v)))
	for _, m := range []float64{1, 2, 2.5, 5, 10} {
		if m*e >= v {
			return m * e
		}
	}
	return 10 * e
}

// xAxis describes a chart's x-axis. The zero value is seconds into the run
// ("s" tick suffix, "t = … s" tooltip header).
type xAxis struct {
	suffix  string  // tick suffix
	tip     string  // tooltip header format with one %s for the x value
	markers bool    // draw a marker at every point (sparse series)
	snap    float64 // hover snaps to a point within this x distance (default xmax/100, at least 1.5)
}

func lineChart(title, unit string, logY bool, g []*Result, get func(*Result) []pt) string {
	return lineChartX(title, unit, logY, xAxis{}, g, get)
}

func lineChartX(title, unit string, logY bool, ax xAxis, g []*Result, get func(*Result) []pt) string {
	if ax == (xAxis{}) { // time axis
		ax.suffix, ax.tip = "s", "t = %s s"
	}
	type ser struct {
		r   *Result
		pts []pt
	}
	var ss []ser
	xmax, ymax, ymin := 1.0, 0.0, math.Inf(1)
	for _, r := range g {
		p := get(r)
		ss = append(ss, ser{r, p})
		for _, v := range p {
			xmax = math.Max(xmax, v.x)
			ymax = math.Max(ymax, v.y)
			if v.y > 0 {
				ymin = math.Min(ymin, v.y)
			}
		}
	}
	xmax = niceMax(xmax)
	var yTicks []float64
	var yOf func(float64) float64
	if logY {
		lo := math.Pow(10, math.Floor(math.Log10(math.Max(ymin, 1))))
		hi := math.Pow(10, math.Ceil(math.Log10(math.Max(ymax, lo*10))))
		for t := lo; t <= hi*1.001; t *= 10 {
			yTicks = append(yTicks, t)
		}
		yOf = func(v float64) float64 {
			v = math.Max(v, lo)
			return padT + plotH - (math.Log10(v)-math.Log10(lo))/(math.Log10(hi)-math.Log10(lo))*plotH
		}
	} else {
		top := niceMax(ymax * 1.05)
		for i := 0; i <= 4; i++ {
			yTicks = append(yTicks, top*float64(i)/4)
		}
		yOf = func(v float64) float64 { return padT + plotH - v/top*plotH }
	}
	xOf := func(v float64) float64 { return padL + v/xmax*plotW }
	fmtY := func(v float64) string {
		switch unit {
		case "latency":
			return fmtUs(int64(v))
		case "cpu":
			return fmt.Sprintf("%.0f%%", v)
		}
		return fmtN(v)
	}

	var b strings.Builder
	b.WriteString(`<figure class="chart"><figcaption>` + html.EscapeString(title) + `</figcaption>`)
	// Legend (always, for >= 2 series).
	if len(ss) > 1 {
		b.WriteString(`<div class="legend">`)
		for _, s := range ss {
			fmt.Fprintf(&b, `<span><i class="key s%d"></i>%s</span>`, slot(s.r.Backend), name(s.r.Backend))
		}
		b.WriteString(`</div>`)
	}
	// Data for the hover layer.
	type js struct {
		Name string       `json:"n"`
		Slot int          `json:"s"`
		Pts  [][2]float64 `json:"p"`
	}
	var data []js
	for _, s := range ss {
		d := js{Name: name(s.r.Backend), Slot: slot(s.r.Backend)}
		for _, p := range s.pts {
			d.Pts = append(d.Pts, [2]float64{p.x, p.y})
		}
		data = append(data, d)
	}
	snap := ax.snap
	if snap <= 0 {
		snap = math.Max(1.5, xmax/100)
	}
	dj, _ := json.Marshal(map[string]any{"series": data, "unit": unit, "xmax": xmax, "log": logY,
		"y": yTickData(yTicks, logY), "pl": padL, "pw": plotW, "pt": padT, "ph": plotH, "snap": snap, "tip": ax.tip})
	fmt.Fprintf(&b, `<svg viewBox="0 0 %d %d" role="img" aria-label="%s" data-chart='%s'>`, cw, ch, html.EscapeString(title), html.EscapeString(string(dj)))
	// Grid + y axis.
	for _, t := range yTicks {
		y := yOf(t)
		fmt.Fprintf(&b, `<line class="grid" x1="%d" x2="%d" y1="%.1f" y2="%.1f"/>`, padL, padL+plotW, y, y)
		fmt.Fprintf(&b, `<text class="tick" x="%d" y="%.1f" text-anchor="end" dy="0.32em">%s</text>`, padL-6, y, fmtY(t))
	}
	for i := 0; i <= 4; i++ {
		x := xmax * float64(i) / 4
		fmt.Fprintf(&b, `<text class="tick" x="%.1f" y="%d" text-anchor="middle">%s%s</text>`, xOf(x), padT+plotH+18, fmtN(x), ax.suffix)
	}
	fmt.Fprintf(&b, `<line class="axis" x1="%d" x2="%d" y1="%d" y2="%d"/>`, padL, padL+plotW, padT+plotH, padT+plotH)
	// Lines with a surface halo, then direct end labels (<= 4 series).
	type endLabel struct {
		y    float64
		name string
		s    int
	}
	var ends []endLabel
	for k := len(ss) - 1; k >= 0; k-- { // reverse: slot 1 is drawn last, on top
		s := ss[k]
		if len(s.pts) == 0 {
			continue
		}
		var d strings.Builder
		for i, p := range s.pts {
			if i == 0 {
				d.WriteString("M")
			} else {
				d.WriteString("L")
			}
			fmt.Fprintf(&d, "%.1f,%.1f", xOf(p.x), yOf(p.y))
		}
		fmt.Fprintf(&b, `<path class="halo" d="%s"/><path class="line s%d" d="%s"/>`, d.String(), slot(s.r.Backend), d.String())
		if ax.markers {
			for _, p := range s.pts {
				fmt.Fprintf(&b, `<circle class="marker s%d" cx="%.1f" cy="%.1f" r="4"/>`, slot(s.r.Backend), xOf(p.x), yOf(p.y))
			}
		}
		last := s.pts[len(s.pts)-1]
		ends = append(ends, endLabel{yOf(last.y), name(s.r.Backend), slot(s.r.Backend)})
	}
	if len(ends) <= 4 {
		sort.Slice(ends, func(i, j int) bool { return ends[i].y < ends[j].y })
		for i := 1; i < len(ends); i++ { // de-collide downwards
			if ends[i].y-ends[i-1].y < 13 {
				ends[i].y = ends[i-1].y + 13
			}
		}
		if n := len(ends); n > 0 && ends[n-1].y > padT+plotH { // then keep inside the plot
			shift := ends[n-1].y - (padT + plotH)
			for i := range ends {
				ends[i].y -= shift
			}
			for i := n - 2; i >= 0; i-- {
				if ends[i+1].y-ends[i].y < 13 {
					ends[i].y = ends[i+1].y - 13
				}
			}
		}
		for _, e := range ends {
			fmt.Fprintf(&b, `<text class="endlabel" x="%d" y="%.1f" dy="0.32em">%s</text>`, padL+plotW+8, e.y, html.EscapeString(e.name))
		}
	}
	fmt.Fprintf(&b, `<g class="hover"><line class="crosshair" y1="%d" y2="%d"/></g>`, padT, padT+plotH)
	fmt.Fprintf(&b, `<rect class="hit" x="%d" y="%d" width="%d" height="%d"/>`, padL, padT, plotW, plotH)
	b.WriteString(`</svg><div class="tip" hidden></div></figure>`)
	return b.String()
}

func yTickData(t []float64, logY bool) []float64 {
	if len(t) == 0 {
		return nil
	}
	return []float64{t[0], t[len(t)-1]}
}

// dotPlot: one row per operation, p50 (hollow) and p99 (filled) per backend on
// a log axis. Latencies span 5 orders of magnitude, so bars from zero would
// hide everything but the slowest backend.
func dotPlot(g []*Result) string {
	var ops []string
	for _, o := range allOps {
		for _, r := range g {
			if r.Ops[o].Latency.Count > 0 {
				ops = append(ops, o)
				break
			}
		}
	}
	if len(ops) == 0 {
		return ""
	}
	lo, hi := math.Inf(1), 0.0
	for _, r := range g {
		for _, o := range ops {
			l := r.Ops[o].Latency
			if l.Count == 0 {
				continue
			}
			lo = math.Min(lo, float64(max(l.P50, 1)))
			hi = math.Max(hi, float64(l.P99))
		}
	}
	lo = math.Pow(10, math.Floor(math.Log10(lo)))
	hi = math.Pow(10, math.Ceil(math.Log10(math.Max(hi, lo*10))))
	const w, rowH, left, right = 1100, 26, 170, 30
	laneH := rowH * len(g)
	h := 40 + len(ops)*(laneH+14)
	xOf := func(v float64) float64 {
		return left + (math.Log10(math.Max(v, lo))-math.Log10(lo))/(math.Log10(hi)-math.Log10(lo))*(w-left-right)
	}
	var b strings.Builder
	b.WriteString(`<figure class="chart wide"><figcaption>Latency by operation — hollow p50, filled p99 (log scale)</figcaption><div class="legend">`)
	for _, r := range g {
		fmt.Fprintf(&b, `<span><i class="key s%d"></i>%s</span>`, slot(r.Backend), name(r.Backend))
	}
	fmt.Fprintf(&b, `</div><svg viewBox="0 0 %d %d" role="img" aria-label="Latency by operation">`, w, h)
	for t := lo; t <= hi*1.001; t *= 10 {
		x := xOf(t)
		fmt.Fprintf(&b, `<line class="grid" x1="%.1f" x2="%.1f" y1="20" y2="%d"/><text class="tick" x="%.1f" y="14" text-anchor="middle">%s</text>`, x, x, h-6, x, fmtUs(int64(t)))
	}
	y := 30
	for _, o := range ops {
		fmt.Fprintf(&b, `<text class="rowlabel" x="0" y="%d" dy="0.32em">%s</text>`, y+laneH/2, opLabel[o])
		for i, r := range g {
			l := r.Ops[o].Latency
			cy := y + i*rowH + rowH/2
			if l.Count == 0 {
				continue
			}
			x50, x99 := xOf(float64(l.P50)), xOf(float64(l.P99))
			fmt.Fprintf(&b, `<g class="dot"><title>%s · %s&#10;p50 %s · p99 %s · p99.9 %s · n=%d</title>`, name(r.Backend), opLabel[o], fmtUs(l.P50), fmtUs(l.P99), fmtUs(l.P999), l.Count)
			fmt.Fprintf(&b, `<line class="range s%d" x1="%.1f" x2="%.1f" y1="%d" y2="%d"/>`, slot(r.Backend), x50, x99, cy, cy)
			fmt.Fprintf(&b, `<circle class="p50 s%d" cx="%.1f" cy="%d" r="5"/><circle class="p99 s%d" cx="%.1f" cy="%d" r="5"/>`, slot(r.Backend), x50, cy, slot(r.Backend), x99, cy)
			fmt.Fprintf(&b, `<text class="dotlabel" x="%.1f" y="%d" dy="0.32em">%s</text>`, x99+10, cy, fmtUs(l.P99))
			fmt.Fprintf(&b, `<rect class="hit" x="%d" y="%d" width="%d" height="%d"/></g>`, left, cy-rowH/2, w-left-right, rowH)
		}
		y += laneH + 14
	}
	b.WriteString(`</svg></figure>`)
	return b.String()
}

func latencyTable(g []*Result) string {
	var b strings.Builder
	b.WriteString(`<details><summary>Latency table (all operations)</summary><div class="table-wrap"><table><thead><tr><th>Operation</th><th>Backend</th><th class="num">ok</th><th class="num">conflict</th><th class="num">error</th><th class="num">p50</th><th class="num">p90</th><th class="num">p99</th><th class="num">p99.9</th><th class="num">max</th></tr></thead><tbody>`)
	for _, o := range allOps {
		for _, r := range g {
			s, ok := r.Ops[o]
			if !ok {
				continue
			}
			l := s.Latency
			fmt.Fprintf(&b, `<tr><td>%s</td><td><span class="key s%d"></span>%s</td><td class="num">%d</td><td class="num">%d</td><td class="num">%d</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td><td class="num">%s</td></tr>`,
				opLabel[o], slot(r.Backend), name(r.Backend), s.OK, s.Conflict, s.Error, fmtUs(l.P50), fmtUs(l.P90), fmtUs(l.P99), fmtUs(l.P999), fmtUs(l.Max))
		}
	}
	b.WriteString(`</tbody></table></div></details>`)
	return b.String()
}

// soldOutShare is the fraction of capacity that counts as sold out: a lone
// seat between two sold ones may never fit anyone's order.
const soldOutShare = 0.999

// sellOutTimes returns, per event, the first second by which 90% and
// soldOutShare of its capacity were confirmed (-1 if never).
func sellOutTimes(r *Result, ev EventInfo) (t90, tAll int) {
	t90, tAll = -1, -1
	key := fmt.Sprintf("sold/%d", ev.ID)
	cum := int64(0)
	for _, s := range r.Timeline {
		cum += s.Counters[key]
		if t90 < 0 && float64(cum) >= 0.9*float64(ev.Capacity) {
			t90 = s.T
		}
		if tAll < 0 && float64(cum) >= soldOutShare*float64(ev.Capacity) {
			tAll = s.T
		}
	}
	return t90, tAll
}

// sellOutTable shows time to sell out per event, when any event sold out.
func sellOutTable(g []*Result, md *strings.Builder) string {
	if len(g) == 0 {
		return ""
	}
	any := false
	for _, r := range g {
		for _, ev := range r.Catalog {
			if _, t := sellOutTimes(r, ev); t >= 0 {
				any = true
			}
		}
	}
	if !any {
		return ""
	}
	secs := func(t int) string {
		if t < 0 {
			return `<span class="muted">not sold out</span>`
		}
		return fmt.Sprintf("%d s", t)
	}
	var b strings.Builder
	b.WriteString(`<h3>Time to sell out</h3><p class="note">Seconds from the start of the run until 90% and 99.9% of an event's seats were confirmed.</p><div class="table-wrap"><table><thead><tr><th>Event</th><th class="num">Capacity</th>`)
	md.WriteString("Time to sell out (90% / 99.9% of seats confirmed):\n\n| Event | Capacity |")
	for _, r := range g {
		fmt.Fprintf(&b, `<th class="num"><span class="key s%d"></span>%s 90%%</th><th class="num">%s sold out</th>`, slot(r.Backend), name(r.Backend), name(r.Backend))
		fmt.Fprintf(md, " %s |", name(r.Backend))
	}
	b.WriteString(`</tr></thead><tbody>`)
	md.WriteString("\n|---|---|" + strings.Repeat("---|", len(g)) + "\n")
	for i, ev := range g[0].Catalog {
		fmt.Fprintf(&b, `<tr><td>%s</td><td class="num">%s</td>`, html.EscapeString(ev.Name), fmtN(float64(ev.Capacity)))
		fmt.Fprintf(md, "| %s | %d |", ev.Name, ev.Capacity)
		for _, r := range g {
			if i >= len(r.Catalog) {
				b.WriteString(`<td></td><td></td>`)
				md.WriteString(" |")
				continue
			}
			t90, tAll := sellOutTimes(r, r.Catalog[i])
			fmt.Fprintf(&b, `<td class="num">%s</td><td class="num">%s</td>`, secs(t90), secs(tAll))
			m := func(t int) string {
				if t < 0 {
					return "–"
				}
				return fmt.Sprintf("%d s", t)
			}
			fmt.Fprintf(md, " %s / %s |", m(t90), m(tAll))
		}
		b.WriteString(`</tr>`)
		md.WriteString("\n")
	}
	b.WriteString(`</tbody></table></div>`)
	md.WriteString("\n")
	return b.String()
}

func correctnessTable(g []*Result) string {
	var b strings.Builder
	b.WriteString(`<details><summary>Correctness per event (ledger vs. database after drain)</summary><p class="note">Oversold: a seat confirmed to two buyers. Phantom: sold in the database but never confirmed to anyone. Lost: confirmed to a buyer but not sold. Stuck: still held after every hold expired and was swept. All must be zero.</p><div class="table-wrap"><table><thead><tr><th>Backend</th><th>Event</th><th class="num">Capacity</th><th class="num">Confirmed (ledger)</th><th class="num">Sold (DB)</th><th class="num">Unknown</th><th class="num">Oversold</th><th class="num">Phantom</th><th class="num">Lost</th><th class="num">Stuck</th></tr></thead><tbody>`)
	for _, r := range g {
		names := map[int]string{}
		for _, e := range r.Catalog {
			names[e.ID] = e.Name
		}
		for _, e := range r.Verify.Events {
			fmt.Fprintf(&b, `<tr><td><span class="key s%d"></span>%s</td><td>%s</td><td class="num">%d</td><td class="num">%d</td><td class="num">%d</td><td class="num">%d</td><td class="num">%d</td><td class="num">%d</td><td class="num">%d</td><td class="num">%d</td></tr>`,
				slot(r.Backend), name(r.Backend), html.EscapeString(names[e.Event]), e.Capacity, e.LedgerSold, e.DBSold, e.Unknown, e.Oversold, e.Phantom, e.Lost, e.StuckHeld)
		}
	}
	b.WriteString(`</tbody></table></div></details>`)
	return b.String()
}

func appendix(g []*Result) string {
	var b strings.Builder
	b.WriteString(`<details><summary>Configuration</summary>`)
	for _, r := range g {
		fmt.Fprintf(&b, `<h4><span class="key s%d"></span>%s (%s mode, started %s, %.0fs wall)</h4><dl>`, slot(r.Backend), name(r.Backend), r.Mode, r.Started.Format(time.RFC3339), r.WallSecs)
		keys := make([]string, 0, len(r.StoreInfo))
		for k := range r.StoreInfo {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		for _, k := range keys {
			v := r.StoreInfo[k]
			if len(v) > 300 {
				v = v[:300] + "…"
			}
			fmt.Fprintf(&b, `<dt>%s</dt><dd>%s</dd>`, html.EscapeString(k), html.EscapeString(v))
		}
		if r.ResTarget != "" {
			fmt.Fprintf(&b, `<dt>resources sampled</dt><dd>%s</dd>`, html.EscapeString(r.ResTarget))
		}
		b.WriteString(`</dl>`)
	}
	if len(g) > 0 {
		hb, _ := json.Marshal(g[0].Host)
		cfg, _ := json.MarshalIndent(g[0].cfg, "", "  ")
		fmt.Fprintf(&b, `<h4>Host</h4><pre>%s</pre><h4>Workload</h4><pre>%s</pre>`, html.EscapeString(string(hb)), html.EscapeString(string(cfg)))
	}
	b.WriteString(`</details>`)
	return b.String()
}

var page = template.Must(template.New("page").Parse(`<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{{.Title}}</title>
<style>
:root{color-scheme:light;
 --surface-0:#f4f3f0;--surface-1:#fcfcfb;--border:#e2e1dc;--grid:#ebeae6;
 --text-primary:#0b0b0b;--text-secondary:#52514e;--text-muted:#77766f;
 --series-1:#2a78d6;--series-2:#eb6834;--series-3:#1baf7a;--series-4:#eda100;--series-5:#e87ba4;
 --good:#1a7f37;--bad:#c62828}
@media (prefers-color-scheme:dark){:root:where(:not([data-theme="light"])){color-scheme:dark;
 --surface-0:#121211;--surface-1:#1a1a19;--border:#2e2e2c;--grid:#262624;
 --text-primary:#f0efec;--text-secondary:#c3c2b7;--text-muted:#8f8e86;
 --series-1:#3987e5;--series-2:#d95926;--series-3:#199e70;--series-4:#c98500;--series-5:#d55181;
 --good:#4cc26b;--bad:#ef6b6b}}
:root[data-theme="dark"]{color-scheme:dark;
 --surface-0:#121211;--surface-1:#1a1a19;--border:#2e2e2c;--grid:#262624;
 --text-primary:#f0efec;--text-secondary:#c3c2b7;--text-muted:#8f8e86;
 --series-1:#3987e5;--series-2:#d95926;--series-3:#199e70;--series-4:#c98500;--series-5:#d55181;
 --good:#4cc26b;--bad:#ef6b6b}
*{box-sizing:border-box}
body{margin:0;background:var(--surface-0);color:var(--text-primary);font:14px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif}
main{max-width:1180px;margin:0 auto;padding:24px 16px 64px}
h1{font-size:24px;margin:0 0 4px}h2{font-size:19px;margin:40px 0 4px}h4{margin:16px 0 4px;font-size:14px}
.sub,.lede,.note{color:var(--text-secondary)}.note{font-size:13px}
.problem{color:var(--bad)}
.charts{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,520px),1fr));gap:16px;margin-top:16px}
.chart{margin:0;background:var(--surface-1);border:1px solid var(--border);border-radius:8px;padding:12px 12px 4px;position:relative}
.chart.wide{margin-top:16px}
figcaption{font-weight:600;margin-bottom:4px}
.legend{display:flex;flex-wrap:wrap;gap:12px;color:var(--text-secondary);font-size:12px;margin-bottom:4px}
.key{display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:6px;vertical-align:-1px}
.s1{--c:var(--series-1)}.s2{--c:var(--series-2)}.s3{--c:var(--series-3)}.s4{--c:var(--series-4)}.s5{--c:var(--series-5)}
.key{background:var(--c)}
svg{width:100%;height:auto;display:block;overflow:visible}
line.grid{stroke:var(--grid);stroke-width:1}
line.axis{stroke:var(--border)}
.tick{fill:var(--text-muted);font-size:11px}
.endlabel,.rowlabel{fill:var(--text-secondary);font-size:12px}
.dotlabel{fill:var(--text-muted);font-size:11px}
path.line{fill:none;stroke:var(--c);stroke-width:2;stroke-linejoin:round;stroke-linecap:round}
path.halo{fill:none;stroke:var(--surface-1);stroke-width:5;stroke-linejoin:round}
circle.marker{fill:var(--c);stroke:var(--surface-1);stroke-width:2}
line.range{stroke:var(--c);stroke-width:2;opacity:.45}
circle.p50{fill:var(--surface-1);stroke:var(--c);stroke-width:2}
circle.p99{fill:var(--c);stroke:var(--surface-1);stroke-width:2}
rect.hit{fill:transparent}
.dot:hover line.range{opacity:1}
.crosshair{stroke:var(--text-muted);stroke-width:1;stroke-dasharray:3 3}
.hover{visibility:hidden}.hover.on{visibility:visible}
.hover circle{stroke:var(--surface-1);stroke-width:2;fill:var(--c)}
.tip{position:absolute;pointer-events:none;background:var(--surface-1);border:1px solid var(--border);border-radius:6px;padding:6px 8px;font-size:12px;box-shadow:0 2px 8px rgb(0 0 0/.12);min-width:150px;z-index:2}
.tip b{display:block;margin-bottom:2px}.tip div{display:flex;justify-content:space-between;gap:12px;color:var(--text-secondary)}
.tip span.v{color:var(--text-primary);font-variant-numeric:tabular-nums}
.table-wrap{overflow-x:auto;margin-top:12px;background:var(--surface-1);border:1px solid var(--border);border-radius:8px}
table{border-collapse:collapse;width:100%;font-size:13px}
th,td{padding:6px 10px;border-bottom:1px solid var(--grid);text-align:left;white-space:nowrap}
th{color:var(--text-secondary);font-weight:600}.num{text-align:right;font-variant-numeric:tabular-nums}
tbody tr:last-child td{border-bottom:0}
.status{font-weight:600}.status.good{color:var(--good)}.status.bad{color:var(--bad)}
.muted{color:var(--text-muted)}
details{margin-top:16px}summary{cursor:pointer;font-weight:600;color:var(--text-secondary)}
dl{display:grid;grid-template-columns:max-content 1fr;gap:2px 12px;font-size:12px;margin:0}
dt{color:var(--text-muted)}dd{margin:0;word-break:break-all}
pre{background:var(--surface-1);border:1px solid var(--border);border-radius:8px;padding:10px;overflow-x:auto;font-size:12px}
</style></head><body><main>
<h1>{{.Title}}</h1>
<p class="sub">Concert seat reservations: every seat is its own SKU, several on-sales spike at once, and no seat may be sold twice. {{.Against}} Generated {{.Generated}}.</p>
{{range .Sections}}{{.}}{{end}}
</main>
<script>
(function(){
 function fmt(u,v){if(u==="latency"){if(v>=1e6)return (v/1e6).toFixed(v>=1e7?0:1)+" s";if(v>=1e3)return (v/1e3).toFixed(v>=1e4?0:1)+" ms";return Math.round(v)+" µs"}
  if(u==="cpu")return v.toFixed(0)+"%";return v>=1e4?(v/1e3).toFixed(0)+"k":v>=1e3?(v/1e3).toFixed(1)+"k":v.toFixed(0)}
 document.querySelectorAll("svg[data-chart]").forEach(function(svg){
  var d=JSON.parse(svg.getAttribute("data-chart")),fig=svg.parentNode,tip=fig.querySelector(".tip"),
   hov=svg.querySelector(".hover"),cross=hov.querySelector(".crosshair"),hit=svg.querySelector("rect.hit"),NS="http://www.w3.org/2000/svg";
  var lo=d.y[0],hi=d.y[1];
  function yOf(v){if(d.log){v=Math.max(v,lo);return d.pt+d.ph-(Math.log10(v)-Math.log10(lo))/(Math.log10(hi)-Math.log10(lo))*d.ph}return d.pt+d.ph-v/hi*d.ph}
  var dots=d.series.map(function(s){var c=document.createElementNS(NS,"circle");c.setAttribute("r","4");c.setAttribute("class","s"+s.s);hov.appendChild(c);return c});
  function near(p,x){var best=null,bd=Infinity;for(var i=0;i<p.length;i++){var dd=Math.abs(p[i][0]-x);if(dd<bd){bd=dd;best=p[i]}}return bd<=d.snap?best:null}
  function move(ev){var r=svg.getBoundingClientRect(),sx=svg.viewBox.baseVal.width/r.width,
    vx=(ev.clientX-r.left)*sx,x=(vx-d.pl)/d.pw*d.xmax;if(x<0||x>d.xmax){leave();return}
   var rows="",X=null;d.series.forEach(function(s,i){var p=near(s.p,x);if(p){X=p[0];dots[i].setAttribute("cx",d.pl+p[0]/d.xmax*d.pw);dots[i].setAttribute("cy",yOf(p[1]));dots[i].style.display="";
     rows+='<div><span><i class="key s'+s.s+'"></i>'+s.n+'</span><span class="v">'+fmt(d.unit,p[1])+'</span></div>'}else dots[i].style.display="none"});
   if(X===null){leave();return}
   var cx=d.pl+X/d.xmax*d.pw;cross.setAttribute("x1",cx);cross.setAttribute("x2",cx);hov.classList.add("on");
   tip.innerHTML="<b>"+d.tip.replace("%s",X)+"</b>"+rows;tip.hidden=false;
   var fr=fig.getBoundingClientRect(),left=ev.clientX-fr.left+14;if(left+tip.offsetWidth>fr.width)left=ev.clientX-fr.left-tip.offsetWidth-14;
   tip.style.left=left+"px";tip.style.top=(ev.clientY-fr.top+10)+"px"}
  function leave(){hov.classList.remove("on");tip.hidden=true}
  hit.addEventListener("pointermove",move);hit.addEventListener("pointerleave",leave);
 });
})();
</script></body></html>`))

// against describes, for the page subtitle, which databases the runs compared
// and whether the SQL ones were tuned (as recorded in their store_info).
func against(results []*Result) string {
	seen := map[string]string{}
	for _, r := range results {
		if _, ok := seen[r.Backend]; ok {
			continue
		}
		var tuned []string
		if r.StoreInfo["availability"] == "counter" {
			tuned = append(tuned, "free-seat counters")
		}
		if r.StoreInfo["mysql_mode"] == "procedure" {
			tuned = append(tuned, "stored procedures")
		}
		if v, ok := r.StoreInfo["autovacuum_naptime"]; ok && v != "1min" {
			tuned = append(tuned, "aggressive autovacuum")
		}
		n := name(r.Backend)
		if len(tuned) > 0 {
			n += " (tuned: " + strings.Join(tuned, ", ") + ")"
		}
		seen[r.Backend] = n
	}
	var sql []string
	stock := true
	for _, b := range []string{"postgres", "mysql", "sqlite"} {
		if n, ok := seen[b]; ok {
			sql = append(sql, n)
			if strings.Contains(n, "tuned") {
				stock = false
			}
		}
	}
	if len(sql) == 0 {
		return ""
	}
	list := sql[0]
	if len(sql) > 1 {
		list = strings.Join(sql[:len(sql)-1], ", ") + " and " + sql[len(sql)-1]
	}
	if stock {
		list = "stock " + list
	}
	return "yesnodb (over Arrow Flight) against " + list + "."
}
