package sqlstore

// Optional free-seat counters (UFR_SQL_AVAIL=counter).
//
// By default Availability counts the free rows in seats, which costs one index
// entry per free seat: tens of thousands per call on a fresh event. With
// counters on, every transition that frees or takes seats also adjusts a
// per-section counter in the same transaction, and Availability sums a few
// counter rows instead. Each section's counter is split into stripes, picked
// by hold id, so concurrent holds in one section rarely wait on the same row
// lock; only the sum of a section's stripes is meaningful, and a single stripe
// may go negative.

import (
	"context"
	"database/sql"
	"fmt"
	"os"
	"sort"
	"strings"

	"ultrafastreservation/internal/catalog"
)

const stripes = 16

// countersFromEnv reports whether UFR_SQL_AVAIL selects counters.
func countersFromEnv() (bool, error) {
	switch v := os.Getenv("UFR_SQL_AVAIL"); v {
	case "", "count":
		return false, nil
	case "counter":
		return true, nil
	default:
		return false, fmt.Errorf("UFR_SQL_AVAIL=%q: want count or counter", v)
	}
}

// setCounters applies UFR_SQL_AVAIL and records the choice in Info.
func (s *Store) setCounters() error {
	on, err := countersFromEnv()
	if err != nil {
		return err
	}
	s.counters = on
	s.info["availability"] = map[bool]string{false: "count", true: "counter"}[on]
	return nil
}

var counterDDL = []string{
	"DROP TABLE IF EXISTS section_free",
	`CREATE TABLE section_free (
		event_id   INT NOT NULL,
		section_id INT NOT NULL,
		stripe     INT NOT NULL,
		free       INT NOT NULL,
		PRIMARY KEY (event_id, section_id, stripe)
	)`,
}

// resetCounters creates and fills section_free: stripe 0 starts with the
// section's size and the other stripes with zero.
func (s *Store) resetCounters(ctx context.Context) error {
	for _, stmt := range counterDDL {
		if _, err := s.w.ExecContext(ctx, stmt); err != nil {
			return fmt.Errorf("%s: %q: %w", s.d.Name(), stmt, err)
		}
	}
	for _, ev := range s.cat.Events {
		var sb strings.Builder
		sb.WriteString("INSERT INTO section_free (event_id, section_id, stripe, free) VALUES ")
		for i, sec := range ev.Sections {
			for st := 0; st < stripes; st++ {
				if i > 0 || st > 0 {
					sb.WriteByte(',')
				}
				free := 0
				if st == 0 {
					free = sec.Size()
				}
				fmt.Fprintf(&sb, "(%d,%d,%d,%d)", ev.ID, sec.ID, st, free)
			}
		}
		if _, err := s.w.ExecContext(ctx, sb.String()); err != nil {
			return err
		}
	}
	return nil
}

// counterDelta is one adjustment of one counter row.
type counterDelta struct {
	ev     catalog.EventID
	sec    int
	stripe int
	n      int
}

// adjust applies deltas in key order, so two transactions touching the same
// rows lock them in the same order.
func (s *Store) adjust(ctx context.Context, tx *sql.Tx, ds []counterDelta) error {
	sort.Slice(ds, func(i, j int) bool {
		a, b := ds[i], ds[j]
		if a.ev != b.ev {
			return a.ev < b.ev
		}
		if a.sec != b.sec {
			return a.sec < b.sec
		}
		return a.stripe < b.stripe
	})
	for _, d := range ds {
		if d.n == 0 {
			continue
		}
		if _, err := tx.ExecContext(ctx, s.q("UPDATE section_free SET free = free + ? WHERE event_id=? AND section_id=? AND stripe=?"), d.n, d.ev, d.sec, d.stripe); err != nil {
			return err
		}
	}
	return nil
}

// takeDeltas returns the decrements for holding seats under hold id.
func takeDeltas(ev *catalog.Event, id uint64, seats []catalog.SeatIdx) []counterDelta {
	by := map[int]int{}
	for _, seat := range seats {
		by[int(ev.SectionOf(seat).ID)]++
	}
	ds := make([]counterDelta, 0, len(by))
	for sec, n := range by {
		ds = append(ds, counterDelta{ev.ID, sec, int(id % stripes), -n})
	}
	return ds
}

// freeDeltas reads, before they are freed, how many held seats each section
// gets back from the given holds. The caller has already moved those holds
// out of the live state, so no one else can change their seats meanwhile.
func (s *Store) freeDeltas(ctx context.Context, tx *sql.Tx, holdIn string) ([]counterDelta, error) {
	rows, err := tx.QueryContext(ctx, fmt.Sprintf("SELECT event_id, section_id, hold_id %% %d, COUNT(*) FROM seats WHERE hold_id IN %s AND status=1 GROUP BY event_id, section_id, hold_id %% %d", stripes, holdIn, stripes))
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var ds []counterDelta
	for rows.Next() {
		var d counterDelta
		if err := rows.Scan(&d.ev, &d.sec, &d.stripe, &d.n); err != nil {
			return nil, err
		}
		ds = append(ds, d)
	}
	return ds, rows.Err()
}

// pgCounterFunctions replace the hold and release functions with versions
// that also maintain section_free. ufr_confirm is unchanged: held to sold does
// not change the free count.
var pgCounterFunctions = []string{
	`CREATE OR REPLACE FUNCTION ufr_hold_seats(p_ev integer, p_exp bigint, p_seats integer[]) RETURNS bigint
	LANGUAGE plpgsql AS $$
	DECLARE id bigint; n integer; r record;
	BEGIN
		SELECT count(*) INTO n FROM (
			SELECT 1 FROM seats WHERE event_id = p_ev AND seat_idx = ANY(p_seats) AND status = 0
			ORDER BY seat_idx FOR UPDATE) s;
		IF n <> cardinality(p_seats) THEN
			RETURN 0;
		END IF;
		INSERT INTO holds (event_id, expires_at, status) VALUES (p_ev, p_exp, 0) RETURNING hold_id INTO id;
		UPDATE seats SET status = 1, hold_id = id WHERE event_id = p_ev AND seat_idx = ANY(p_seats);
		FOR r IN SELECT section_id, count(*) AS k FROM seats WHERE event_id = p_ev AND seat_idx = ANY(p_seats)
				GROUP BY section_id ORDER BY section_id LOOP
			UPDATE section_free SET free = free - r.k
			WHERE event_id = p_ev AND section_id = r.section_id AND stripe = id % 16; -- 16 = stripes
		END LOOP;
		RETURN id;
	END $$`,
	`CREATE OR REPLACE FUNCTION ufr_hold_best(p_ev integer, p_sec integer, p_n integer, p_exp bigint,
		OUT hold bigint, OUT picked text)
	LANGUAGE plpgsql AS $$
	DECLARE ids integer[];
	BEGIN
		SELECT array_agg(seat_idx ORDER BY seat_idx) INTO ids FROM (
			SELECT seat_idx FROM seats WHERE event_id = p_ev AND section_id = p_sec AND status = 0
			ORDER BY seat_idx LIMIT p_n FOR UPDATE SKIP LOCKED) s;
		IF ids IS NULL OR cardinality(ids) < p_n THEN
			hold := 0;
			RETURN;
		END IF;
		INSERT INTO holds (event_id, expires_at, status) VALUES (p_ev, p_exp, 0) RETURNING hold_id INTO hold;
		UPDATE seats SET status = 1, hold_id = hold WHERE event_id = p_ev AND seat_idx = ANY(ids);
		UPDATE section_free SET free = free - p_n
		WHERE event_id = p_ev AND section_id = p_sec AND stripe = hold % 16;
		picked := array_to_string(ids, ',');
	END $$`,
	`CREATE OR REPLACE FUNCTION ufr_release(p_hold bigint) RETURNS boolean
	LANGUAGE plpgsql AS $$
	DECLARE r record;
	BEGIN
		UPDATE holds SET status = 3 WHERE hold_id = p_hold AND status = 0;
		IF NOT FOUND THEN
			RETURN false;
		END IF;
		FOR r IN SELECT event_id, section_id, count(*) AS k FROM seats WHERE hold_id = p_hold AND status = 1
				GROUP BY event_id, section_id ORDER BY event_id, section_id LOOP
			UPDATE section_free SET free = free + r.k
			WHERE event_id = r.event_id AND section_id = r.section_id AND stripe = p_hold % 16;
		END LOOP;
		UPDATE seats SET status = 0, hold_id = NULL WHERE hold_id = p_hold AND status = 1;
		RETURN true;
	END $$`,
}
