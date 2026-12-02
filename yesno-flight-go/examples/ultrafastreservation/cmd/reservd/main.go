// Command reservd is the reservation HTTP API server over a pluggable backend.
//
//	reservd -backend yesno|postgres|mysql|sqlite [-dsn ...] [-listen :8080]
package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"ultrafastreservation/internal/api"
	"ultrafastreservation/internal/backend"
	"ultrafastreservation/internal/catalog"
)

func main() {
	var (
		be       = flag.String("backend", "sqlite", "backend: yesno, postgres, mysql, sqlite")
		dsn      = flag.String("dsn", "", "backend DSN/address (default matches deploy/compose.yaml)")
		conns    = flag.Int("conns", 0, "connection pool size (0 = backend default)")
		listen   = flag.String("listen", "127.0.0.1:8080", "HTTP listen address")
		specFile = flag.String("catalog", "", "catalog spec JSON (default: built-in 5-event spec)")
		ttl      = flag.Duration("ttl", 10*time.Minute, "default hold TTL")
		maxTTL   = flag.Duration("max-ttl", 30*time.Minute, "maximum hold TTL a client may request")
		sweep    = flag.Duration("sweep", 500*time.Millisecond, "expiry sweep interval (0 disables)")
		reset    = flag.Bool("reset", false, "reset backend state at startup")
		labels   = flag.Bool("labels", false, "include seat labels in hold responses")
	)
	flag.Parse()
	log := slog.New(slog.NewTextHandler(os.Stderr, nil))

	spec := catalog.DefaultSpec()
	if *specFile != "" {
		b, err := os.ReadFile(*specFile)
		if err == nil {
			err = json.Unmarshal(b, &spec)
		}
		if err != nil {
			log.Error("catalog spec", "err", err)
			os.Exit(1)
		}
	}
	cat, err := catalog.Generate(spec)
	if err != nil {
		log.Error("catalog", "err", err)
		os.Exit(1)
	}
	st, err := backend.Open(*be, *dsn, *conns, cat)
	if err != nil {
		log.Error("open backend", "backend", *be, "err", err)
		os.Exit(1)
	}
	defer st.Close()

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()
	if *reset {
		t0 := time.Now()
		if err := st.Reset(ctx); err != nil {
			log.Error("reset", "err", err)
			os.Exit(1)
		}
		log.Info("reset", "seats", cat.TotalSeats(), "took", time.Since(t0))
	}
	if *sweep > 0 {
		go api.RunSweeper(ctx, st, *sweep, log, nil)
	}
	srv := &http.Server{
		Addr:              *listen,
		Handler:           (&api.Server{Store: st, Catalog: cat, DefaultTTL: *ttl, MaxTTL: *maxTTL, Labels: *labels, Log: log}).Handler(),
		ReadHeaderTimeout: 5 * time.Second,
	}
	go func() {
		<-ctx.Done()
		sctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		_ = srv.Shutdown(sctx)
	}()
	log.Info("reservd listening", "addr", *listen, "backend", st.Name(), "events", len(cat.Events), "seats", cat.TotalSeats())
	if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		log.Error("serve", "err", err)
		os.Exit(1)
	}
}
