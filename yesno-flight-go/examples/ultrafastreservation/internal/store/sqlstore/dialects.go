package sqlstore

import (
	"context"
	"database/sql"
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"

	"github.com/go-sql-driver/mysql"
	"github.com/jackc/pgx/v5/pgconn"
	_ "github.com/jackc/pgx/v5/stdlib" // registers "pgx"
	sqlite3 "github.com/mattn/go-sqlite3"

	"ultrafastreservation/internal/catalog"
)

// ---------------------------------------------------------------- SQLite

type sqliteDialect struct{}

func (sqliteDialect) Name() string           { return "sqlite" }
func (sqliteDialect) Rebind(q string) string { return q }
func (sqliteDialect) SkipLocked() string     { return "" }
func (sqliteDialect) Schema() []string {
	return []string{
		"DROP TABLE IF EXISTS seats",
		"DROP TABLE IF EXISTS holds",
		`CREATE TABLE seats (
			event_id   INTEGER NOT NULL,
			seat_idx   INTEGER NOT NULL,
			section_id INTEGER NOT NULL,
			status     INTEGER NOT NULL DEFAULT 0,
			hold_id    INTEGER,
			PRIMARY KEY (event_id, seat_idx)
		) WITHOUT ROWID`,
		"CREATE INDEX seats_free ON seats (event_id, section_id, status, seat_idx)",
		"CREATE INDEX seats_hold ON seats (hold_id)",
		`CREATE TABLE holds (
			hold_id    INTEGER PRIMARY KEY,
			event_id   INTEGER NOT NULL,
			expires_at INTEGER NOT NULL,
			status     INTEGER NOT NULL DEFAULT 0
		)`,
		"CREATE INDEX holds_exp ON holds (status, expires_at)",
	}
}
func (sqliteDialect) InsertHold(ctx context.Context, tx *sql.Tx, ev catalog.EventID, exp int64) (uint64, error) {
	res, err := tx.ExecContext(ctx, "INSERT INTO holds (event_id, expires_at, status) VALUES (?,?,0)", ev, exp)
	if err != nil {
		return 0, err
	}
	id, err := res.LastInsertId()
	return uint64(id), err
}
func (sqliteDialect) Retryable(err error) bool {
	var e sqlite3.Error
	if errors.As(err, &e) {
		return e.Code == sqlite3.ErrBusy || e.Code == sqlite3.ErrLocked
	}
	return false
}

// OpenSQLite opens a file-backed SQLite store in WAL mode with
// synchronous=FULL (an fsync per commit, matching the other backends).
// Writes go through a single connection — SQLite has one writer, and queueing
// in Go is cheaper than spinning on SQLITE_BUSY. Reads use a separate pool.
func OpenSQLite(path string, readConns int, cat *catalog.Catalog) (*Store, error) {
	if readConns <= 0 {
		readConns = 8
	}
	base := "file:" + path + "?_journal_mode=WAL&_synchronous=FULL&_busy_timeout=10000&_foreign_keys=0"
	w, err := sql.Open("sqlite3", base+"&_txlock=immediate")
	if err != nil {
		return nil, err
	}
	w.SetMaxOpenConns(1)
	w.SetMaxIdleConns(1)
	w.SetConnMaxLifetime(0)
	r, err := sql.Open("sqlite3", base+"&_query_only=1")
	if err != nil {
		w.Close()
		return nil, err
	}
	r.SetMaxOpenConns(readConns)
	r.SetMaxIdleConns(readConns)
	if err := w.Ping(); err != nil {
		return nil, errors.Join(err, w.Close(), r.Close())
	}
	return New(sqliteDialect{}, w, r, cat, map[string]string{
		"journal_mode": "WAL", "synchronous": "FULL", "write_conns": "1",
		"read_conns": strconv.Itoa(readConns), "path": path,
	}), nil
}

// ---------------------------------------------------------------- PostgreSQL

type pgDialect struct{}

func (pgDialect) Name() string       { return "postgres" }
func (pgDialect) SkipLocked() string { return " FOR UPDATE SKIP LOCKED" }
func (pgDialect) Rebind(q string) string {
	if !strings.Contains(q, "?") {
		return q
	}
	var b strings.Builder
	n := 0
	for i := 0; i < len(q); i++ {
		if q[i] == '?' {
			n++
			b.WriteByte('$')
			b.WriteString(strconv.Itoa(n))
		} else {
			b.WriteByte(q[i])
		}
	}
	return b.String()
}
func (pgDialect) Schema() []string {
	return append([]string{
		"DROP TABLE IF EXISTS seats",
		"DROP TABLE IF EXISTS holds",
		`CREATE TABLE seats (
			event_id   integer  NOT NULL,
			seat_idx   integer  NOT NULL,
			section_id integer  NOT NULL,
			status     smallint NOT NULL DEFAULT 0,
			hold_id    bigint,
			PRIMARY KEY (event_id, seat_idx)
		) WITH (fillfactor = 70)`,
		"CREATE INDEX seats_free ON seats (event_id, section_id, status, seat_idx)",
		"CREATE INDEX seats_hold ON seats (hold_id)",
		`CREATE TABLE holds (
			hold_id    bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
			event_id   integer  NOT NULL,
			expires_at bigint   NOT NULL,
			status     smallint NOT NULL DEFAULT 0
		)`,
		"CREATE INDEX holds_exp ON holds (status, expires_at)",
	}, pgFunctions...)
}

// pgFunctions do each hold, confirm and release in one round trip, so
// PostgreSQL is compared at its best rather than at four round trips per
// transaction. They report outcomes as return values, never by raising, so a
// lost race costs no more than it does in the transaction path. Seats are
// locked in index order, as the transaction path's UPDATE does.
var pgFunctions = []string{
	`CREATE OR REPLACE FUNCTION ufr_hold_seats(p_ev integer, p_exp bigint, p_seats integer[]) RETURNS bigint
	LANGUAGE plpgsql AS $$
	DECLARE id bigint; n integer;
	BEGIN
		SELECT count(*) INTO n FROM (
			SELECT 1 FROM seats WHERE event_id = p_ev AND seat_idx = ANY(p_seats) AND status = 0
			ORDER BY seat_idx FOR UPDATE) s;
		IF n <> cardinality(p_seats) THEN
			RETURN 0;
		END IF;
		INSERT INTO holds (event_id, expires_at, status) VALUES (p_ev, p_exp, 0) RETURNING hold_id INTO id;
		UPDATE seats SET status = 1, hold_id = id WHERE event_id = p_ev AND seat_idx = ANY(p_seats);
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
		picked := array_to_string(ids, ',');
	END $$`,
	`CREATE OR REPLACE FUNCTION ufr_confirm(p_hold bigint, p_now bigint) RETURNS boolean
	LANGUAGE plpgsql AS $$
	BEGIN
		UPDATE holds SET status = 1 WHERE hold_id = p_hold AND status = 0 AND expires_at > p_now;
		IF NOT FOUND THEN
			RETURN false;
		END IF;
		UPDATE seats SET status = 2 WHERE hold_id = p_hold AND status = 1;
		RETURN true;
	END $$`,
	`CREATE OR REPLACE FUNCTION ufr_release(p_hold bigint) RETURNS boolean
	LANGUAGE plpgsql AS $$
	BEGIN
		UPDATE holds SET status = 3 WHERE hold_id = p_hold AND status = 0;
		IF NOT FOUND THEN
			RETURN false;
		END IF;
		UPDATE seats SET status = 0, hold_id = NULL WHERE hold_id = p_hold AND status = 1;
		RETURN true;
	END $$`,
}

func (pgDialect) InsertHold(ctx context.Context, tx *sql.Tx, ev catalog.EventID, exp int64) (uint64, error) {
	var id uint64
	err := tx.QueryRowContext(ctx, "INSERT INTO holds (event_id, expires_at, status) VALUES ($1,$2,0) RETURNING hold_id", ev, exp).Scan(&id)
	return id, err
}
func (pgDialect) Retryable(err error) bool {
	var e *pgconn.PgError
	if errors.As(err, &e) {
		switch e.Code {
		case "40001", "40P01", "55P03", "53300":
			return true
		}
	}
	return false
}

// OpenPostgres opens a PostgreSQL store. dsn is a pgx URL or keyword string.
func OpenPostgres(dsn string, conns int, cat *catalog.Catalog) (*Store, error) {
	if conns <= 0 {
		conns = 64
	}
	db, err := sql.Open("pgx", dsn)
	if err != nil {
		return nil, err
	}
	db.SetMaxOpenConns(conns)
	db.SetMaxIdleConns(conns)
	if err := db.Ping(); err != nil {
		db.Close()
		return nil, err
	}
	// UFR_PG_MODE=tx selects the multi-statement transaction path (four round
	// trips per hold); the default calls one stored function per operation.
	procs := os.Getenv("UFR_PG_MODE") != "tx"
	mode := map[bool]string{true: "function", false: "transaction"}[procs]
	info := map[string]string{"conns": strconv.Itoa(conns), "isolation": "READ COMMITTED", "pg_mode": mode}
	for _, k := range []string{"server_version", "synchronous_commit", "fsync", "wal_sync_method", "shared_buffers", "max_connections", "autovacuum_naptime"} {
		var v string
		if err := db.QueryRow("SHOW " + k).Scan(&v); err == nil {
			info[k] = v
		}
	}
	st := New(pgDialect{}, db, nil, cat, info)
	if procs {
		st.calls = pgCalls
	}
	if err := st.setCounters(); err != nil {
		db.Close()
		return nil, err
	}
	return st, nil
}

// ---------------------------------------------------------------- MySQL

type mysqlDialect struct{}

func (mysqlDialect) Name() string           { return "mysql" }
func (mysqlDialect) Rebind(q string) string { return q }
func (mysqlDialect) SkipLocked() string     { return " FOR UPDATE SKIP LOCKED" }
func (mysqlDialect) Schema() []string {
	return []string{
		"DROP TABLE IF EXISTS seats",
		"DROP TABLE IF EXISTS holds",
		`CREATE TABLE seats (
			event_id   INT      NOT NULL,
			seat_idx   INT      NOT NULL,
			section_id INT      NOT NULL,
			status     SMALLINT NOT NULL DEFAULT 0,
			hold_id    BIGINT,
			PRIMARY KEY (event_id, seat_idx),
			KEY seats_free (event_id, section_id, status, seat_idx),
			KEY seats_hold (hold_id)
		) ENGINE=InnoDB`,
		`CREATE TABLE holds (
			hold_id    BIGINT   NOT NULL AUTO_INCREMENT PRIMARY KEY,
			event_id   INT      NOT NULL,
			expires_at BIGINT   NOT NULL,
			status     SMALLINT NOT NULL DEFAULT 0,
			KEY holds_exp (status, expires_at)
		) ENGINE=InnoDB`,
	}
}
func (mysqlDialect) InsertHold(ctx context.Context, tx *sql.Tx, ev catalog.EventID, exp int64) (uint64, error) {
	res, err := tx.ExecContext(ctx, "INSERT INTO holds (event_id, expires_at, status) VALUES (?,?,0)", ev, exp)
	if err != nil {
		return 0, err
	}
	id, err := res.LastInsertId()
	return uint64(id), err
}
func (mysqlDialect) Retryable(err error) bool {
	var e *mysql.MySQLError
	if errors.As(err, &e) {
		switch e.Number {
		case 1213, 1205, 1040: // deadlock, lock wait timeout, too many connections
			return true
		}
	}
	return false
}

// OpenMySQL opens a MySQL store at READ COMMITTED.
// dsn is a go-sql-driver DSN, e.g. "ufr:ufr@tcp(127.0.0.1:3306)/ufr".
func OpenMySQL(dsn string, conns int, cat *catalog.Catalog) (*Store, error) {
	if conns <= 0 {
		conns = 64
	}
	cfg, err := mysql.ParseDSN(dsn)
	if err != nil {
		return nil, err
	}
	if cfg.Params == nil {
		cfg.Params = map[string]string{}
	}
	cfg.Params["transaction_isolation"] = "'READ-COMMITTED'"
	cfg.InterpolateParams = true // one round trip per statement, like pgx's extended protocol pipelining
	cfg.MaxAllowedPacket = 64 << 20
	db, err := sql.Open("mysql", cfg.FormatDSN())
	if err != nil {
		return nil, err
	}
	db.SetMaxOpenConns(conns)
	db.SetMaxIdleConns(conns)
	if err := db.Ping(); err != nil {
		db.Close()
		return nil, err
	}
	calls, mode, err := mysqlModeFromEnv()
	if err != nil {
		db.Close()
		return nil, err
	}
	info := map[string]string{"conns": strconv.Itoa(conns), "isolation": "READ COMMITTED", "mysql_mode": mode}
	for _, k := range []string{"version", "innodb_flush_log_at_trx_commit", "sync_binlog", "log_bin", "innodb_buffer_pool_size", "innodb_flush_method", "innodb_doublewrite"} {
		var name, v string
		if err := db.QueryRow("SHOW VARIABLES LIKE '"+k+"'").Scan(&name, &v); err == nil {
			info[k] = v
		}
	}
	st := New(mysqlDialect{}, db, nil, cat, info)
	st.calls = calls
	if err := st.setCounters(); err != nil {
		db.Close()
		return nil, err
	}
	return st, nil
}

// Open dispatches on backend name.
func Open(backend, dsn string, conns int, cat *catalog.Catalog) (*Store, error) {
	switch backend {
	case "sqlite":
		return OpenSQLite(dsn, conns, cat)
	case "postgres":
		return OpenPostgres(dsn, conns, cat)
	case "mysql":
		return OpenMySQL(dsn, conns, cat)
	}
	return nil, fmt.Errorf("unknown SQL backend %q", backend)
}
