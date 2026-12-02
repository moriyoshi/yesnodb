// Command rtt measures what one round costs on each backend, unloaded and at a
// fixed concurrency (closed loop), so the per-operation gap between backends
// can be split into "number of rounds" and "cost of a round".
//
// It runs two families of probes:
//
//   - primitives: the smallest durable write and the smallest read each
//     backend offers (yesno: InsertOne, Apply, a DoGet; SQL: an autocommit
//     UPDATE, a multi-statement transaction, a stored-function call, SELECT 1);
//
//   - store operations: HoldSeats, HoldBest, Confirm and Release through the
//     same store.Store the benchmark uses.
//
//     rtt -backend yesno -c 1,16 -n 2000
package main

import (
	"context"
	"database/sql"
	"flag"
	"fmt"
	"log/slog"
	"math/rand/v2"
	"os"
	"slices"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	yn "github.com/moriyoshi/yesnodb/yesno-flight-go"

	"ultrafastreservation/internal/backend"
	"ultrafastreservation/internal/catalog"
	"ultrafastreservation/internal/store"
)

func main() {
	var (
		be    = flag.String("backend", "", "backend: "+strings.Join(backend.Names, ", "))
		dsn   = flag.String("dsn", "", "backend DSN/address (default matches deploy/compose.yaml)")
		conns = flag.Int("conns", 0, "connection pool size (0 = backend default)")
		cs    = flag.String("c", "1,16", "comma-separated concurrency levels")
		n     = flag.Int("n", 2000, "operations per probe per concurrency level")
		only  = flag.String("only", "", "run only probes whose name contains this")
	)
	flag.Parse()
	log := slog.New(slog.NewTextHandler(os.Stderr, nil))
	if *be == "" {
		log.Error("need -backend")
		os.Exit(1)
	}
	if *dsn == "" {
		*dsn = backend.DefaultDSN(*be)
	}
	var levels []int
	for _, f := range strings.Split(*cs, ",") {
		v, err := strconv.Atoi(strings.TrimSpace(f))
		if err != nil || v < 1 {
			log.Error("bad -c", "value", f)
			os.Exit(1)
		}
		levels = append(levels, v)
	}
	ctx := context.Background()

	prims, closePrims, err := primitives(ctx, *be, *dsn)
	if err != nil {
		log.Error("primitives", "err", err)
		os.Exit(1)
	}
	defer closePrims()

	cat, err := catalog.Generate(catalog.DefaultSpec())
	if err != nil {
		log.Error("catalog", "err", err)
		os.Exit(1)
	}
	st, err := backend.Open(*be, *dsn, *conns, cat)
	if err != nil {
		log.Error("open", "err", err)
		os.Exit(1)
	}
	defer st.Close()

	fmt.Printf("backend=%s n=%d info=%v\n", *be, *n, st.Info())
	fmt.Printf("%-14s %4s %8s %9s %9s %9s %9s %6s\n", "probe", "c", "ops/s", "p50", "p90", "p99", "max", "errs")
	for _, c := range levels {
		for _, p := range prims {
			if *only != "" && !strings.Contains(p.name, *only) {
				continue
			}
			report(p.name, c, run(ctx, c, *n, p.fn))
		}
		if err := st.Reset(ctx); err != nil {
			log.Error("reset", "err", err)
			os.Exit(1)
		}
		for _, p := range storeProbes(st, cat) {
			if *only != "" && !strings.Contains(p.name, *only) {
				continue
			}
			report(p.name, c, run(ctx, c, *n, p.fn))
		}
	}
}

type probe struct {
	name string
	// fn performs one operation for worker w, iteration i, and returns how
	// long the measured part took (setup such as creating a hold to confirm
	// is excluded).
	fn func(ctx context.Context, w, i int) (time.Duration, error)
}

type result struct {
	lat    []time.Duration
	errs   int
	wall   time.Duration
	sample error
}

func run(ctx context.Context, c, n int, fn func(context.Context, int, int) (time.Duration, error)) result {
	var next atomic.Int64
	var mu sync.Mutex
	var r result
	var wg sync.WaitGroup
	t0 := time.Now()
	for w := 0; w < c; w++ {
		wg.Add(1)
		go func(w int) {
			defer wg.Done()
			var lat []time.Duration
			errs := 0
			var sample error
			for {
				i := int(next.Add(1)) - 1
				if i >= n {
					break
				}
				d, err := fn(ctx, w, i)
				if err != nil {
					errs++
					sample = err
					continue
				}
				lat = append(lat, d)
			}
			mu.Lock()
			r.lat = append(r.lat, lat...)
			r.errs += errs
			if sample != nil {
				r.sample = sample
			}
			mu.Unlock()
		}(w)
	}
	wg.Wait()
	r.wall = time.Since(t0)
	return r
}

func report(name string, c int, r result) {
	slices.Sort(r.lat)
	q := func(p float64) string {
		if len(r.lat) == 0 {
			return "-"
		}
		return fmtDur(r.lat[min(len(r.lat)-1, int(p*float64(len(r.lat))))])
	}
	max := "-"
	if len(r.lat) > 0 {
		max = fmtDur(r.lat[len(r.lat)-1])
	}
	fmt.Printf("%-14s %4d %8.0f %9s %9s %9s %9s %6d\n", name, c, float64(len(r.lat))/r.wall.Seconds(), q(.5), q(.9), q(.99), max, r.errs)
	if r.sample != nil {
		fmt.Printf("  last error: %v\n", r.sample)
	}
}

func fmtDur(d time.Duration) string {
	return strconv.FormatFloat(float64(d)/float64(time.Millisecond), 'f', 2, 64) + "ms"
}

func timed(f func() error) (time.Duration, error) {
	t := time.Now()
	err := f()
	return time.Since(t), err
}

// ------------------------------------------------------------ primitives

func primitives(ctx context.Context, be, dsn string) ([]probe, func(), error) {
	switch be {
	case "yesno":
		return yesnoPrimitives(dsn)
	case "postgres", "mysql":
		return sqlPrimitives(ctx, be, dsn)
	}
	return nil, func() {}, nil
}

// Probe keys use kind 0xF0, which the store never writes; Reset clears them.
const probeKind = uint64(0xF0) << 56

func yesnoPrimitives(addr string) ([]probe, func(), error) {
	const nconns = 8
	var clients []*yn.Client
	for i := 0; i < nconns; i++ {
		c, err := yn.Dial(addr, yn.WithInsecureTransport())
		if err != nil {
			return nil, nil, err
		}
		clients = append(clients, c)
	}
	closeAll := func() {
		for _, c := range clients {
			c.Close()
		}
	}
	var rr atomic.Uint64
	cl := func() *yn.Client { return clients[rr.Add(1)%nconns] }
	var seq atomic.Uint64
	seq.Store(uint64(time.Now().UnixNano()) & (1<<40 - 1))
	readKey := probeKind | 1
	if _, err := clients[0].Apply(context.Background(), []yn.Mutation{yn.Insert(readKey, 1), yn.Insert(readKey, 2)}); err != nil {
		closeAll()
		return nil, nil, err
	}
	ticket, err := yn.Ticket{Key: readKey, PrefixLo: 0, PrefixHi: 1, Wire: yn.SetWireOrdinals, Expression: yn.Key(readKey)}.Encode()
	if err != nil {
		closeAll()
		return nil, nil, err
	}
	return []probe{
		{"yn_read", func(ctx context.Context, w, i int) (time.Duration, error) {
			return timed(func() error {
				r, err := cl().FetchTicket(ctx, ticket)
				if err != nil {
					return err
				}
				defer r.Release()
				for r.Next() {
				}
				return r.Err()
			})
		}},
		{"yn_insert_one", func(ctx context.Context, w, i int) (time.Duration, error) {
			// One key per worker, as seat claims on many sections would be.
			k := probeKind | 0x100 | uint64(w)
			o := seq.Add(1)
			return timed(func() error {
				won, err := cl().InsertOne(ctx, k, o)
				if err == nil && !won {
					err = fmt.Errorf("insert_one lost on a fresh ordinal")
				}
				return err
			})
		}},
		{"yn_apply1", func(ctx context.Context, w, i int) (time.Duration, error) {
			k := probeKind | 0x200 | uint64(w)
			o := seq.Add(1)
			return timed(func() error {
				_, err := cl().Apply(ctx, []yn.Mutation{yn.Insert(k, o)})
				return err
			})
		}},
		{"yn_apply4", func(ctx context.Context, w, i int) (time.Duration, error) {
			// Four keys, likely on different shards: a hold's publish shape.
			o := seq.Add(1)
			m := make([]yn.Mutation, 4)
			for j := range m {
				m[j] = yn.Insert(probeKind|0x300|uint64(w*4+j), o)
			}
			return timed(func() error {
				_, err := cl().Apply(ctx, m)
				return err
			})
		}},
	}, closeAll, nil
}

func sqlPrimitives(ctx context.Context, be, dsn string) ([]probe, func(), error) {
	driver := map[string]string{"postgres": "pgx", "mysql": "mysql"}[be]
	db, err := sql.Open(driver, dsn)
	if err != nil {
		return nil, nil, err
	}
	db.SetMaxOpenConns(64)
	db.SetMaxIdleConns(64)
	const rows = 4096
	setup := []string{
		"DROP TABLE IF EXISTS ufr_probe",
		"CREATE TABLE ufr_probe (id integer PRIMARY KEY, v bigint NOT NULL)",
	}
	if be == "postgres" {
		setup = append(setup,
			fmt.Sprintf("INSERT INTO ufr_probe SELECT g, 0 FROM generate_series(0, %d) g", rows-1),
			`CREATE OR REPLACE FUNCTION ufr_probe2(a integer, b integer) RETURNS void LANGUAGE plpgsql AS $$
			BEGIN
				UPDATE ufr_probe SET v = v + 1 WHERE id = a;
				UPDATE ufr_probe SET v = v + 1 WHERE id = b;
			END $$`)
	} else {
		var sb strings.Builder
		sb.WriteString("INSERT INTO ufr_probe VALUES ")
		for i := 0; i < rows; i++ {
			if i > 0 {
				sb.WriteByte(',')
			}
			fmt.Fprintf(&sb, "(%d,0)", i)
		}
		setup = append(setup, sb.String())
	}
	for _, q := range setup {
		if _, err := db.ExecContext(ctx, q); err != nil {
			db.Close()
			return nil, nil, fmt.Errorf("%q: %w", q, err)
		}
	}
	ph := func(q string) string {
		if be != "postgres" {
			return q
		}
		n := 0
		var b strings.Builder
		for i := 0; i < len(q); i++ {
			if q[i] == '?' {
				n++
				b.WriteString("$" + strconv.Itoa(n))
			} else {
				b.WriteByte(q[i])
			}
		}
		return b.String()
	}
	upd := ph("UPDATE ufr_probe SET v = v + 1 WHERE id = ?")
	// Each worker owns its rows, so no probe waits on a row lock.
	row := func(w, i, j int) int { return (w*64 + (i*2+j)%64) % rows }
	ps := []probe{
		{"sql_select1", func(ctx context.Context, w, i int) (time.Duration, error) {
			return timed(func() error {
				var v int
				return db.QueryRowContext(ctx, "SELECT 1").Scan(&v)
			})
		}},
		{"sql_commit1", func(ctx context.Context, w, i int) (time.Duration, error) {
			return timed(func() error {
				_, err := db.ExecContext(ctx, upd, row(w, i, 0))
				return err
			})
		}},
		{"sql_tx2", func(ctx context.Context, w, i int) (time.Duration, error) {
			// BEGIN, two UPDATEs, COMMIT: the shape of a hold or confirm.
			return timed(func() error {
				tx, err := db.BeginTx(ctx, nil)
				if err != nil {
					return err
				}
				if _, err := tx.ExecContext(ctx, upd, row(w, i, 0)); err != nil {
					tx.Rollback()
					return err
				}
				if _, err := tx.ExecContext(ctx, upd, row(w, i, 1)); err != nil {
					tx.Rollback()
					return err
				}
				return tx.Commit()
			})
		}},
	}
	if be == "postgres" {
		ps = append(ps, probe{"sql_func2", func(ctx context.Context, w, i int) (time.Duration, error) {
			// The same two UPDATEs in one stored-function call: one round trip.
			return timed(func() error {
				_, err := db.ExecContext(ctx, "SELECT ufr_probe2($1, $2)", row(w, i, 0), row(w, i, 1))
				return err
			})
		}})
	}
	return ps, func() {
		db.ExecContext(context.Background(), "DROP TABLE IF EXISTS ufr_probe")
		db.Close()
	}, nil
}

// ------------------------------------------------------------ store ops

// storeProbes exercise the store at scattered random seats, so they measure
// the cost of an operation rather than contention.
func storeProbes(st store.Store, cat *catalog.Catalog) []probe {
	const ttl = 5 * time.Minute
	randSeats := func(ev *catalog.Event, k int) []catalog.SeatIdx {
		// k consecutive seats in one row of a random section.
		sec := &ev.Sections[rand.IntN(len(ev.Sections))]
		row := rand.IntN(sec.Rows)
		start := sec.Lo + catalog.SeatIdx(row*sec.SeatsPerRow+rand.IntN(sec.SeatsPerRow-k+1))
		out := make([]catalog.SeatIdx, k)
		for j := range out {
			out[j] = start + catalog.SeatIdx(j)
		}
		return out
	}
	randEvent := func() *catalog.Event { return cat.Events[rand.IntN(len(cat.Events))] }
	pick := func(k int) func(context.Context, int, int) (time.Duration, error) {
		return func(ctx context.Context, w, i int) (time.Duration, error) {
			ev := randEvent()
			seats := randSeats(ev, k)
			var h store.Hold
			d, err := timed(func() error {
				var err error
				h, err = st.HoldSeats(ctx, ev.ID, seats, ttl)
				return err
			})
			if err == nil {
				err = st.Release(ctx, h.Ref) // keep the house from filling up
			}
			return d, err
		}
	}
	return []probe{
		{"hold_pick1", pick(1)},
		{"hold_pick3", pick(3)},
		{"hold_best2", func(ctx context.Context, w, i int) (time.Duration, error) {
			ev := randEvent()
			sec := ev.Sections[rand.IntN(len(ev.Sections))]
			var h store.Hold
			d, err := timed(func() error {
				var err error
				h, err = st.HoldBest(ctx, ev.ID, sec.ID, 2, ttl)
				return err
			})
			if err == nil {
				err = st.Release(ctx, h.Ref)
			}
			return d, err
		}},
		{"confirm3", func(ctx context.Context, w, i int) (time.Duration, error) {
			ev := randEvent()
			h, err := st.HoldSeats(ctx, ev.ID, randSeats(ev, 3), ttl)
			if err != nil {
				return 0, err
			}
			return timed(func() error { return st.Confirm(ctx, h.Ref) })
		}},
		{"release3", func(ctx context.Context, w, i int) (time.Duration, error) {
			ev := randEvent()
			h, err := st.HoldSeats(ctx, ev.ID, randSeats(ev, 3), ttl)
			if err != nil {
				return 0, err
			}
			return timed(func() error { return st.Release(ctx, h.Ref) })
		}},
		{"availability", func(ctx context.Context, w, i int) (time.Duration, error) {
			ev := randEvent()
			return timed(func() error { _, err := st.Availability(ctx, ev.ID); return err })
		}},
	}
}
