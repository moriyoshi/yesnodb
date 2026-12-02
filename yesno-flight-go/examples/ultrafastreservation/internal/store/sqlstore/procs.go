package sqlstore

// Server-side routines: one round trip per hold, confirm and release.
//
// PostgreSQL uses the plpgsql functions in pgFunctions (and pgCounterFunctions
// when counters are on). MySQL uses the stored procedures built by
// mysqlProcs. Each runs the same statements as the transaction path, in the
// same lock order, and reports a lost race as a return value rather than an
// error, so the caller's retry policy only sees deadlocks and timeouts.

import (
	"fmt"
	"os"
	"strings"

	"ultrafastreservation/internal/catalog"
)

// procCalls are the per-dialect call statements. Each returns one row:
// hold id (0 = lost) for holds, hold id plus a comma-separated seat list for
// best-available, and a boolean for confirm and release.
type procCalls struct {
	holdSeats string
	seatsArg  func([]catalog.SeatIdx) string
	holdBest  string
	confirm   string
	release   string
	// ddl returns the statements Reset runs after the schema (and after the
	// counter table, if any) to install the routines.
	ddl func(counters bool) []string
}

var pgCalls = &procCalls{
	holdSeats: "SELECT ufr_hold_seats($1, $2, $3::integer[])",
	seatsArg:  pgArray,
	holdBest:  "SELECT hold, picked FROM ufr_hold_best($1, $2, $3, $4)",
	confirm:   "SELECT ufr_confirm($1, $2)",
	release:   "SELECT ufr_release($1)",
	ddl: func(counters bool) []string {
		// The plain functions are part of the schema; the counter versions
		// replace them.
		if counters {
			return pgCounterFunctions
		}
		return nil
	},
}

var mysqlCalls = &procCalls{
	holdSeats: "CALL ufr_hold_seats(?, ?, ?)",
	seatsArg: func(s []catalog.SeatIdx) string {
		l := inList(s)
		return l[1 : len(l)-1]
	},
	holdBest: "CALL ufr_hold_best(?, ?, ?, ?)",
	confirm:  "CALL ufr_confirm(?, ?)",
	release:  "CALL ufr_release(?)",
	ddl:      mysqlProcs,
}

// mysqlModeFromEnv reads UFR_MYSQL_MODE: "tx" (default) runs each operation as
// a multi-statement transaction from the client, "proc" as one CALL.
func mysqlModeFromEnv() (*procCalls, string, error) {
	switch v := os.Getenv("UFR_MYSQL_MODE"); v {
	case "", "tx":
		return nil, "transaction", nil
	case "proc":
		return mysqlCalls, "procedure", nil
	default:
		return nil, "", fmt.Errorf("UFR_MYSQL_MODE=%q: want tx or proc", v)
	}
}

// mysqlProcs returns DROP+CREATE statements for the MySQL procedures. MySQL
// commits each statement of a procedure on its own unless the procedure opens
// a transaction, so each one does, and rolls back on any error before
// re-raising it.
func mysqlProcs(counters bool) []string {
	// cnt includes a counter statement only when counters are on.
	cnt := func(stmt string) string {
		if !counters {
			return ""
		}
		return stmt
	}
	const onError = `DECLARE EXIT HANDLER FOR SQLEXCEPTION BEGIN ROLLBACK; RESIGNAL; END;`
	procs := []struct{ name, body string }{
		{"ufr_hold_seats", `(IN p_ev INT, IN p_exp BIGINT, IN p_seats TEXT)
BEGIN
	DECLARE v_id BIGINT;
	DECLARE v_n INT;
	DECLARE v_k INT;
	` + onError + `
	SET v_n = 1 + LENGTH(p_seats) - LENGTH(REPLACE(p_seats, ',', ''));
	START TRANSACTION;
	INSERT INTO holds (event_id, expires_at, status) VALUES (p_ev, p_exp, 0);
	SET v_id = LAST_INSERT_ID();
	-- p_seats is a list of integers built by the client.
	SET @ufr_q = CONCAT('UPDATE seats SET status=1, hold_id=', v_id,
		' WHERE event_id=', p_ev, ' AND seat_idx IN (', p_seats, ') AND status=0');
	PREPARE ufr_s FROM @ufr_q;
	EXECUTE ufr_s;
	SET v_k = ROW_COUNT();
	DEALLOCATE PREPARE ufr_s;
	IF v_k <> v_n THEN
		ROLLBACK;
		SELECT 0;
	ELSE
		` + cnt(`UPDATE section_free f JOIN (
			SELECT section_id, COUNT(*) AS k FROM seats WHERE hold_id = v_id GROUP BY section_id) x
			ON f.event_id = p_ev AND f.section_id = x.section_id AND f.stripe = v_id % 16
			SET f.free = f.free - x.k;`) + `
		COMMIT;
		SELECT v_id;
	END IF;
END`},
		{"ufr_hold_best", `(IN p_ev INT, IN p_sec INT, IN p_n INT, IN p_exp BIGINT)
BEGIN
	DECLARE v_id BIGINT;
	DECLARE v_ids TEXT;
	DECLARE v_k INT;
	` + onError + `
	START TRANSACTION;
	SELECT GROUP_CONCAT(seat_idx ORDER BY seat_idx), COUNT(*) INTO v_ids, v_k FROM (
		SELECT seat_idx FROM seats WHERE event_id = p_ev AND section_id = p_sec AND status = 0
		ORDER BY seat_idx LIMIT p_n FOR UPDATE SKIP LOCKED) s;
	IF v_k < p_n THEN
		ROLLBACK;
		SELECT 0, '';
	ELSE
		INSERT INTO holds (event_id, expires_at, status) VALUES (p_ev, p_exp, 0);
		SET v_id = LAST_INSERT_ID();
		-- The picked rows are already locked; update them by primary key.
		SET @ufr_q = CONCAT('UPDATE seats SET status=1, hold_id=', v_id,
			' WHERE event_id=', p_ev, ' AND seat_idx IN (', v_ids, ')');
		PREPARE ufr_s FROM @ufr_q;
		EXECUTE ufr_s;
		DEALLOCATE PREPARE ufr_s;
		` + cnt(`UPDATE section_free SET free = free - p_n
			WHERE event_id = p_ev AND section_id = p_sec AND stripe = v_id % 16;`) + `
		COMMIT;
		SELECT v_id, v_ids;
	END IF;
END`},
		{"ufr_confirm", `(IN p_hold BIGINT, IN p_now BIGINT)
BEGIN
	` + onError + `
	START TRANSACTION;
	UPDATE holds SET status = 1 WHERE hold_id = p_hold AND status = 0 AND expires_at > p_now;
	IF ROW_COUNT() = 0 THEN
		ROLLBACK;
		SELECT FALSE;
	ELSE
		UPDATE seats SET status = 2 WHERE hold_id = p_hold AND status = 1;
		COMMIT;
		SELECT TRUE;
	END IF;
END`},
		{"ufr_release", `(IN p_hold BIGINT)
BEGIN
	` + onError + `
	START TRANSACTION;
	UPDATE holds SET status = 3 WHERE hold_id = p_hold AND status = 0;
	IF ROW_COUNT() = 0 THEN
		ROLLBACK;
		SELECT FALSE;
	ELSE
		` + cnt(`UPDATE section_free f JOIN (
			SELECT event_id, section_id, COUNT(*) AS k FROM seats WHERE hold_id = p_hold AND status = 1
			GROUP BY event_id, section_id) x
			ON f.event_id = x.event_id AND f.section_id = x.section_id AND f.stripe = p_hold % 16
			SET f.free = f.free + x.k;`) + `
		UPDATE seats SET status = 0, hold_id = NULL WHERE hold_id = p_hold AND status = 1;
		COMMIT;
		SELECT TRUE;
	END IF;
END`},
	}
	var out []string
	for _, p := range procs {
		out = append(out, "DROP PROCEDURE IF EXISTS "+p.name,
			"CREATE PROCEDURE "+p.name+" "+strings.TrimSpace(p.body))
	}
	return out
}
