// Command spike runs a reservation workload against one backend, verifies the
// result and writes a JSON result file for cmd/report.
//
// Direct mode drives the store package in-process (isolates database cost):
//
//	spike -backend yesno -scenario onsale-spike -peak 2000 -duration 60s
//
// HTTP mode drives a running reservd end to end:
//
//	spike -http http://127.0.0.1:8080 -scenario onsale-spike
package main

import (
	"context"
	"encoding/json"
	"flag"
	"fmt"
	"log/slog"
	"os"
	"os/signal"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"syscall"
	"time"

	"ultrafastreservation/internal/api"
	"ultrafastreservation/internal/backend"
	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/metrics"
	"ultrafastreservation/internal/store"
	"ultrafastreservation/internal/workload"
)

// Result is the file format consumed by cmd/report.
type Result struct {
	Backend   string                       `json:"backend"`
	Mode      string                       `json:"mode"`
	Label     string                       `json:"label,omitempty"`
	Started   time.Time                    `json:"started"`
	WallSecs  float64                      `json:"wall_secs"`
	Config    workload.Config              `json:"config"`
	Catalog   []EventInfo                  `json:"catalog"`
	StoreInfo map[string]string            `json:"store_info"`
	Host      map[string]string            `json:"host"`
	Ops       map[string]metrics.OpSummary `json:"ops"`
	Timeline  []metrics.Second             `json:"timeline"`
	Arrivals  workload.Stats               `json:"arrivals"`
	Retries   uint64                       `json:"retries"`
	Drained   int                          `json:"drained"`
	Verify    workload.Verification        `json:"verify"`
	Resources []workload.ResourceSample    `json:"resources,omitempty"`
	ResTarget string                       `json:"resources_target,omitempty"`
}

// EventInfo is the catalog summary stored with a result.
type EventInfo struct {
	ID       catalog.EventID `json:"id"`
	Name     string          `json:"name"`
	Venue    string          `json:"venue"`
	Capacity int             `json:"capacity"`
	Sections int             `json:"sections"`
}

func main() {
	var (
		be       = flag.String("backend", "", "backend for direct mode: "+strings.Join(backend.Names, ", "))
		dsn      = flag.String("dsn", "", "backend DSN/address (default matches deploy/compose.yaml)")
		conns    = flag.Int("conns", 0, "connection pool size (0 = backend default)")
		httpURL  = flag.String("http", "", "drive a running reservd at this base URL instead (HTTP mode)")
		httpConn = flag.Int("http-conns", 2048, "max HTTP connections in HTTP mode")
		scenario = flag.String("scenario", "onsale-spike", "scenario: "+strings.Join(workload.Scenarios, ", "))
		peak     = flag.Float64("peak", 1000, "per-event peak session arrival rate (sessions/s)")
		duration = flag.Duration("duration", 60*time.Second, "arrival phase length")
		ttl      = flag.Duration("ttl", 0, "override hold TTL")
		seed     = flag.Uint64("seed", 1, "workload seed")
		specFile = flag.String("catalog", "", "catalog spec JSON for direct mode (default: built-in)")
		out      = flag.String("out", "results", "output directory")
		label    = flag.String("label", "", "free-form label stored in the result")
		res      = flag.String("resources", "", "sample DB CPU/mem: docker:<container>, pid:<pid>, self")
		noReset  = flag.Bool("no-reset", false, "do not reset backend state before the run")
		cfgOut   = flag.Bool("print-config", false, "print the resolved workload config and exit")
	)
	flag.Parse()
	log := slog.New(slog.NewTextHandler(os.Stderr, nil))
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	var st store.Store
	var cat *catalog.Catalog
	mode := "direct"
	var err error
	if *httpURL != "" {
		mode = "http"
		c := api.NewClient(strings.TrimRight(*httpURL, "/"), *httpConn)
		if cat, err = c.Catalog(ctx); err != nil {
			fatal(log, "fetch catalog", err)
		}
		st = c
	} else {
		if *be == "" {
			fatal(log, "flags", fmt.Errorf("need -backend or -http"))
		}
		spec := catalog.DefaultSpec()
		if *specFile != "" {
			b, err := os.ReadFile(*specFile)
			if err == nil {
				err = json.Unmarshal(b, &spec)
			}
			if err != nil {
				fatal(log, "catalog spec", err)
			}
		}
		if cat, err = catalog.Generate(spec); err != nil {
			fatal(log, "catalog", err)
		}
		if st, err = backend.Open(*be, *dsn, *conns, cat); err != nil {
			fatal(log, "open backend", err)
		}
	}
	defer st.Close()

	cfg, err := workload.Scenario(*scenario, cat, *peak, *duration)
	if err != nil {
		fatal(log, "scenario", err)
	}
	cfg.Seed = *seed
	if *ttl > 0 {
		cfg.TTL = *ttl
	}
	if *cfgOut {
		b, _ := json.MarshalIndent(cfg, "", "  ")
		fmt.Println(string(b))
		return
	}

	name := st.Name()
	if !*noReset {
		t0 := time.Now()
		if err := st.Reset(ctx); err != nil {
			fatal(log, "reset", err)
		}
		log.Info("reset", "backend", name, "seats", cat.TotalSeats(), "took", time.Since(t0).Round(time.Millisecond))
	}
	info := st.Info()
	retries0 := st.Retries()

	start := time.Now()
	rec := metrics.New(start)
	sampler, err := workload.StartSampler(ctx, *res, start)
	if err != nil {
		fatal(log, "resources", err)
	}
	drv := &workload.Driver{Store: st, Catalog: cat, Config: cfg, Rec: rec, RunSweeper: mode == "direct"}
	log.Info("run", "backend", name, "mode", mode, "scenario", cfg.Scenario, "peak", *peak, "duration", cfg.Duration, "events", len(cat.Events))
	progress := startProgress(ctx, rec, log)
	ledger, stats := drv.Run(ctx)
	progress()
	log.Info("arrivals done; draining", "arrivals", stats.Arrivals, "dropped", stats.Dropped, "elapsed", time.Since(start).Round(time.Second))
	drained, err := drv.Drain(ctx)
	if err != nil {
		log.Warn("drain", "err", err)
	}
	wall := time.Since(start)
	ver := workload.Verify(ctx, st, cat, ledger)
	ops, timeline := rec.Snapshot()

	r := Result{
		Backend: name, Mode: mode, Label: *label, Started: start, WallSecs: wall.Seconds(),
		Config: cfg, StoreInfo: info, Host: hostInfo(), Ops: ops, Timeline: timeline,
		Arrivals: stats, Retries: st.Retries() - retries0, Drained: drained, Verify: ver,
		Resources: sampler.Samples(), ResTarget: sampler.Target,
	}
	for _, e := range cat.Events {
		r.Catalog = append(r.Catalog, EventInfo{ID: e.ID, Name: e.Name, Venue: e.Venue, Capacity: e.Capacity, Sections: len(e.Sections)})
	}
	if err := os.MkdirAll(*out, 0o755); err != nil {
		fatal(log, "mkdir", err)
	}
	path := filepath.Join(*out, fmt.Sprintf("%s-%s-%s.json", cfg.Scenario, name, mode))
	b, _ := json.MarshalIndent(r, "", " ")
	if err := os.WriteFile(path, b, 0o644); err != nil {
		fatal(log, "write", err)
	}
	printSummary(r)
	log.Info("wrote result", "path", path)
	if !ver.OK {
		log.Error("VERIFICATION FAILED", "problems", ver.Problems)
		os.Exit(2)
	}
}

func fatal(log *slog.Logger, what string, err error) {
	log.Error(what, "err", err)
	os.Exit(1)
}

func hostInfo() map[string]string {
	h := map[string]string{"goos": runtime.GOOS, "goarch": runtime.GOARCH, "cpus": fmt.Sprint(runtime.NumCPU()), "go": runtime.Version()}
	if b, err := os.ReadFile("/proc/cpuinfo"); err == nil {
		for _, line := range strings.Split(string(b), "\n") {
			if k, v, ok := strings.Cut(line, ":"); ok && (strings.TrimSpace(k) == "model name" || strings.TrimSpace(k) == "CPU part") {
				h["cpu"] = strings.TrimSpace(v)
				break
			}
		}
	}
	return h
}

// startProgress logs a one-line status every 5 seconds.
func startProgress(ctx context.Context, rec *metrics.Recorder, log *slog.Logger) func() {
	ctx, cancel := context.WithCancel(ctx)
	go func() {
		t := time.NewTicker(5 * time.Second)
		defer t.Stop()
		var prev map[string]metrics.OpSummary
		for {
			select {
			case <-ctx.Done():
				return
			case <-t.C:
			}
			ops, _ := rec.Snapshot()
			var parts []string
			names := make([]string, 0, len(ops))
			for n := range ops {
				names = append(names, n)
			}
			sort.Strings(names)
			for _, n := range names {
				o := ops[n]
				d := o.OK + o.Conflict + o.Error
				if p, ok := prev[n]; ok {
					d -= p.OK + p.Conflict + p.Error
				}
				parts = append(parts, fmt.Sprintf("%s=%d/s p99=%s", n, d/5, time.Duration(o.Latency.P99)*time.Microsecond))
			}
			prev = ops
			log.Info("progress", "t", time.Since(rec.Start()).Round(time.Second), "ops", strings.Join(parts, " "))
		}
	}()
	return cancel
}

func printSummary(r Result) {
	fmt.Printf("\n== %s (%s) — %s, %.0fs wall ==\n", r.Backend, r.Mode, r.Config.Scenario, r.WallSecs)
	fmt.Printf("%-10s %9s %9s %7s %9s %9s %9s %9s\n", "op", "ok", "conflict", "error", "p50", "p99", "p99.9", "max")
	names := make([]string, 0, len(r.Ops))
	for n := range r.Ops {
		names = append(names, n)
	}
	sort.Strings(names)
	us := func(v int64) string { return (time.Duration(v) * time.Microsecond).String() }
	for _, n := range names {
		o := r.Ops[n]
		fmt.Printf("%-10s %9d %9d %7d %9s %9s %9s %9s\n", n, o.OK, o.Conflict, o.Error, us(o.Latency.P50), us(o.Latency.P99), us(o.Latency.P999), us(o.Latency.Max))
	}
	sold := 0
	for _, e := range r.Verify.Events {
		sold += e.DBSold
	}
	fmt.Printf("arrivals=%d dropped=%d retries=%d sold=%d verify=%v\n", r.Arrivals.Arrivals, r.Arrivals.Dropped, r.Retries, sold, r.Verify.OK)
	for _, p := range r.Verify.Problems {
		fmt.Println("  PROBLEM:", p)
	}
}
