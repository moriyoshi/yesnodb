# ultrafastreservation

A concert seat-reservation system used as a benchmark. It compares
[yesnodb](../../../README.md) (over Arrow Flight) with stock **PostgreSQL 17**, **MySQL 8.4**
and **SQLite**. None of the SQL backends uses a yesno integration.

- Every seat is its own SKU.
- Several events go on sale with overlapping spikes.
- No seat may ever be sold twice.

The harness drives an open-loop spike workload, checks the database against a
client-side ledger after every run, and renders an HTML report.

```
spike (load generator) ──HTTP──> reservd (API server) ──> Store backend
      └── direct mode: in-process Store, no HTTP ──────────>  yesno │ postgres │ mysql │ sqlite
report <── results/*.json
```

## Quick start

```sh
# 1. Build the yesnod image from the repository root (one-time; slow).
(cd ../../.. && docker build -f yesno-server/dist/Dockerfile -t ufr-yesnod:local .)
#    yesno >= d1cecdb: also route each event to one shard (creation-only setting).
export UFR_YESNOD_CONFIG=yesnod-affinity.toml

# 2. Run every backend, one database at a time on fresh volumes, then render the report.
scripts/bench.sh --scenario onsale-spike --peak 1000 --duration 60s --mode both
open results/<timestamp>/report.html        # summary.md sits beside it
```

Manual use:

```sh
docker compose -f deploy/compose.yaml --profile postgres up -d --wait
go run ./cmd/spike -backend postgres -scenario hot-seat -peak 2000 -duration 30s
go run ./cmd/reservd -backend yesno -reset          # then: curl 127.0.0.1:8080/events
go run ./cmd/spike -http http://127.0.0.1:8080 -scenario onsale-spike
go run ./cmd/report -o results/report.html results/
```

Two more tools:

```sh
# Capacity sweep: bench.sh at several peaks, one report that compares backends across rates.
scripts/sweep.sh --peaks "300 600 900 1200 1500" --backends "yesno postgres" --duration 20s

# Cost of one round, unloaded and at fixed concurrency (closed loop): raw primitives
# (yesno InsertOne/Apply/DoGet; SQL autocommit UPDATE, transaction, stored function)
# and the store's own operations.
go run ./cmd/rtt -backend yesno -c 1,16,64 -n 2000
```

Tests: `go test -race ./...` always runs the SQLite suite. Bring up compose, then set
`UFR_PG_DSN`, `UFR_MYSQL_DSN` and `UFR_YESNO_ADDR`, and the same conformance and
concurrency suite (`internal/store/storetest`) runs against the other backends.

## HTTP API (`reservd`)

| | |
|---|---|
| `GET /events` | catalog: events, sections, seat ranges |
| `GET /events/{id}/availability` | free seats per section |
| `POST /events/{id}/holds` | `{"seats":[…]}` (pick specific) or `{"section":S,"quantity":N}` (best available). Both are all-or-nothing. Returns 201 with a hold token, 409 `seat_taken` or `sold_out` |
| `POST /holds/{token}/confirm` | 200, or 410 `hold_expired` |
| `DELETE /holds/{token}` | release a hold |
| `POST /admin/reset`, `POST /admin/sweep`, `GET /admin/events/{id}/dump`, `GET /admin/info` | harness plumbing |

A hold expires after its TTL. A sweeper releases expired holds, and it races
confirm safely: exactly one of them wins.

## Workload (`spike`)

- **Open-loop arrivals.** Arrivals follow a non-homogeneous Poisson process. A slow
  backend builds a backlog; it does not get a gentler request rate. That avoids
  coordinated omission.
- **Session mix.** The default is 10% browse, 55% best-available and 35%
  pick-specific. Pick-specific seats are chosen with Zipf popularity over sections
  and rows.
- **Order size and retries.** A session wants 1–6 seats, and a refused user tries
  elsewhere up to twice.
- **After a successful hold.** 20% abandon (the hold expires), 5% release, and the
  rest confirm after 0.5–3s.

| scenario | shape |
|---|---|
| `onsale-spike` | 5 events with staggered on-sales; each ramps to `-peak` in 2s, then decays. The spikes overlap. |
| `hot-seat` | every event at once; 80% pick-specific in the first 3 rows of the most popular sections |
| `sustained` | constant `-peak` on every event |
| `sellout-race` | everything on sale at t=0 and nobody abandons; measures time to sell out |

**Verification** runs after every run, once all holds have expired and been
swept. It fails the run (exit code 2) if any of these hold:

- **oversold:** a seat was confirmed to two buyers;
- **phantom:** a seat is sold in the DB but was never confirmed to anyone;
- **lost:** a seat was confirmed to a buyer but is not sold;
- **stuck:** a seat is still held;
- **availability off:** a section's reported free count differs from its
  capacity minus the seats sold or held.

## How each backend books a seat

### SQL (one implementation, three dialects: `internal/store/sqlstore`)

The schema is the textbook one:

- `seats(event_id, seat_idx, section_id, status, hold_id)` with PK `(event_id, seat_idx)`;
- `holds(hold_id, event_id, expires_at, status)`.

Every transition is a conditional `UPDATE … WHERE status = …` inside a READ
COMMITTED transaction, and the affected row count is checked:

- **Pick specific:** `UPDATE seats SET status=held … WHERE seat_idx IN (…) AND status=free`.
  Fewer rows than requested means rollback.
- **Best available:** on PostgreSQL and MySQL, `SELECT … ORDER BY seat_idx LIMIT n FOR UPDATE SKIP LOCKED`
  then `UPDATE`. On SQLite, the same statements under `BEGIN IMMEDIATE`; SQLite has a single
  writer connection, and reads use a separate pool.
- **Confirm and sweep** both start with `UPDATE holds … WHERE status=live`. The row lock picks
  one winner.

On PostgreSQL, hold, best-available, confirm and release each run as one PL/pgSQL
function call (`ufr_hold_seats`, `ufr_hold_best`, `ufr_confirm`, `ufr_release`), so
each is one round trip instead of four. That is PostgreSQL's strongest stock shape,
and yesnodb is compared against it. `UFR_PG_MODE=tx` selects the multi-statement
transaction path instead; the result's `store_info.pg_mode` records which ran.

Two options apply the tuning described under
[Tuning PostgreSQL and MySQL](#tuning-postgresql-and-mysql). Both are off by
default:

- **`UFR_SQL_AVAIL=counter`** (PostgreSQL and MySQL) keeps a free-seat counter
  per section in `section_free`. Every hold, release and sweep adjusts it in the
  same transaction as the seats. Availability then sums a few counter rows
  instead of counting every free seat. Each section's counter is split into 16
  rows, chosen by hold id, so concurrent holds rarely wait on one row lock.
- **`UFR_MYSQL_MODE=proc`** runs hold, best-available, confirm and release on
  MySQL as one stored-procedure `CALL` each, the counterpart of PostgreSQL's
  functions. The default, `tx`, is the multi-statement transaction path.

`store_info.availability` and `store_info.mysql_mode` record which ran, and
`UFR_COMPOSE_OVERRIDE=deploy/compose.tuned.yaml` makes `bench.sh` start the
databases with the tuned server settings.

Durability:

- PostgreSQL: `synchronous_commit=on`.
- MySQL: `innodb_flush_log_at_trx_commit=1`, binlog off.
- SQLite: WAL with `synchronous=FULL`.

### yesnodb (`internal/store/yesno`)

yesnodb stores sets of u64 ordinals under u64 keys. Every decision in this
backend is a test-and-set on one ordinal, decided under the shard lock:

| key (`kind:8 \| event:24 \| sub:32`) | ordinals | role |
|---|---|---|
| `TAKEN(e, section)` | seat | **claim**: the seat must be absent |
| `SOLD(e, section)` | seat | confirmed seats |
| `HOLD(e, seq)` | seats plus one expiry tag | durable hold record |
| `RESOLVED(e, seq % 64)` | seq | **arbiter**: confirm, release and expiry each insert here; exactly one wins |
| `EXP(e, second)` | hold id | expiry index scanned by the sweeper |
| `IDBLOCK(e)` | block | hold-id blocks leased with `InsertOne` |

There are two modes. `store_info.mode` records which one ran.

**Conditional** is the default when the server supports it (yesno `d1cecdb` and
later). Every operation is one all-or-nothing `Apply`:

| operation | the one `Apply` |
|---|---|
| pick specific | `InsertIfAbsent(TAKEN, s)` for each seat, plus the `HOLD` rows and `EXP` |
| best available | `TakeFirstAbsentInto(TAKEN(e, section), lo, hi, n → HOLD)` plus `EXP`; the server picks the n lowest free seats under the shard lock |
| confirm | `InsertIfAbsent(RESOLVED, seq)` plus `SOLD` and `CONFIRMED`, minus `EXP` |
| release, expiry | `InsertIfAbsent(RESOLVED, seq)` minus the `TAKEN` seats and `EXP` |

A failed condition applies nothing, on any shard: no saga, no compensation, no
orphan window. Every key of an event shares bits 32–55, so with
`db.shard_key_mask = "0x00ffffff00000000"` (`deploy/yesnod-affinity.toml`) each
operation commits on one shard. Without the mask, a batch that spans three or
four shards costs about twice as much.

**Saga** is the path for older servers, and `UFR_YESNO_MODE=saga` forces it. It
uses `InsertOne`, yesnodb's only conditional primitive before `d1cecdb`:

- **Multi-seat holds:**
  1. Claim each seat in parallel.
  2. If any claim loses, remove the claims you won. Only a seat's winner ever
     removes it.
  3. Publish `HOLD` and `EXP` in a second `Apply`.
- **Best available:** reads free seats in a window and claims them. After a lost
  claim it spreads over the window.
- **Confirm and release:** win `RESOLVED`, then commit the effect separately.

Saga mode has two limitations. During compensation, a losing request briefly
owns seats. A crash between two commits orphans seats.

In both modes:

- **Confirm and release** take the hold's seats and expiry second from the hold
  token, authenticated with an HMAC, so the `HOLD` record is not read back. A
  token the process cannot verify falls back to reading it.
- **Availability** is one DoGet: the event's `TAKEN` union as a bitvector (8 KiB
  per 65,536 seats), popcounted per section on the client.
- **Expiry** has one-second granularity.
- **Reads** are snapshots, not linearizable reads. That is harmless here, because
  the conditional write is the authority.

## Findings about yesnodb surfaced by this benchmark

These were reported upstream. Items 1, 2, 3 and 5 are fixed in yesno `547a0b2`.
Item 6 is fixed in `76f41b1`, which also fixed a durability bug the report led to.
Item 7, an overload regression in `76f41b1`, is fixed in `3bd9cda`. Item 4 is
addressed in `d1cecdb`.

1. **Fixed: the ticket-lease registry could wedge the server.** Every
   `GetFlightInfo` pinned a snapshot lease for a fixed 30s. Under write-heavy load
   the leases filled `db.max_readers` within seconds. Expired leases were swept
   only after a successful snapshot, so every read then failed with
   `snapshot registry is full` until restart. Now:
   - a full registry releases leases and retries;
   - leases are capped at half of `max_readers`;
   - the TTL is set with `server.flight.ticket_lease_secs`.

   This client still reads through version-0 tickets sent straight to `DoGet`:
   one round trip and no lease.
2. **Fixed: a hand-built ticket for a bare `Key(k)` was served from the header's
   `Key` field.** With `Key = 0` it silently returned key 0's set. A mismatch is
   now refused with `InvalidArgument`, and this client sets `Ticket.Key`.
3. **Fixed: commit latency was bounded by WAL growth.** The per-shard WALs are now
   zero-filled 4 MiB ahead and synced once, so a commit's `fdatasync` persists no
   size change. An unloaded single-row commit went from about 3.7ms to about 1.3ms.
4. **Addressed in `d1cecdb`: there was no conditional multi-key write.** A
   multi-seat hold cost two commit rounds (claims, then publish), and so did a
   confirm (arbiter, then `SOLD`). The SQL backends do each in one transaction.
   `d1cecdb` adds three things:
   - all-or-nothing conditional batches (`InsertIfAbsent`, `RemoveIfPresent`);
   - `TakeFirstAbsent`, where the server picks the n lowest free ordinals;
   - shard affinity (`db.shard_key_mask`).

   Each store operation is now one single-shard commit (see the yesnodb
   section).
5. **Fixed: overload surfaced as gRPC `Internal`.** "commit ring is full" and
   "snapshot registry is full" are now `RESOURCE_EXHAUSTED` over Flight.

6. **Fixed in `76f41b1` (shards sync in rounds): each shard had its own WAL fsync stream.** Under concurrent load, fewer
   shards gave *lower* commit latency, because one group commit covers more
   writers: at 300 sessions/s/event, confirm p50 was 5.0ms with 1 shard and 14ms
   with 32. At 1500 sessions/s/event, 4 shards sold about 24% more than 1.
   `deploy/yesnod.toml` uses 4. A WAL shared across shards, or group commit across
   shards, would remove the trade-off.

7. **Fixed in `3bd9cda`: write throughput collapsed under sustained overload
   after `76f41b1`.** `76f41b1` makes `commit()` wait until `visible` reaches its
   version, which fixes acknowledged commits that recovery could discard. That
   released committers in bursts, and every committer that found a checkpoint due
   queued to run one of its own, holding the shard locks in turn (a pre-existing
   checkpoint stampede). At 1500 sessions/s/event with 4 shards, writes fell to
   about 300–400/s and seats sold from 70k to 53k; confirm p99 rose to 19s.
   `3bd9cda` leaves a due checkpoint to the one already running. Two runs of the
   same scenario now sell 72.7k and 72.1k seats, with confirm p99 at 3.0s (5.0s on
   `547a0b2`). At 300 sessions/s/event, `76f41b1`'s latency gains are kept: hold-best
   p50 7.0ms, hold-pick 4.5ms, confirm 5.7ms (547a0b2: 9.0, 5.3, 7.4ms).

## Results (yesno d1cecdb)

**Which runs are in this repository.** Only the summaries of four runs are
checked in: `results/latest/`, `results/sweep-tuned/` and
`results/four-d1cecdb/` (`summary.md` and `report.html` each), and the logs of
`results/scen-d1cecdb/`. The per-run JSON and every other run cited below
(`results/rtt/`, `results/sweep-phase3*`, `results/tune-screen/`,
`results/scen-tuned/` and the `-loaded` variants among them) were left out for
size. Their figures are quoted as measured, and running the commands in Quick
start regenerates them. In the checked-in reports and in the tables below, the
"Verified" and "Keeps up" columns say `yes` or `no` where the original runs
printed check marks.

These come from a 20-core aarch64 box. Each DB container is capped at 4 CPUs and
8 GiB, and every commit is fsynced. yesno runs in conditional mode with shard
affinity, and PostgreSQL uses its stored functions. Unless a section says
otherwise, the scenario is onsale-spike in direct mode. The capacity-sweep
report is `results/latest/report.html`.

These sections compare yesno with PostgreSQL and MySQL **as configured in
`deploy/compose.yaml`, with the textbook schema**. Much of the gap closes when
the SQL side is tuned: see [Tuning PostgreSQL and MySQL](#tuning-postgresql-and-mysql).

The sweep and the per-operation numbers were measured on a quiet host (load
average 1–2). Two earlier sweeps, taken while another project's test suite kept
the load average around 23 (`results/sweep-phase3-loaded*`,
`results/sweep-phase3-high*`), found the same keep-up rates.

### Capacity sweep

The same workload runs at increasing peak arrival rates. A backend **keeps up**
when hold and confirm p99 stay under 100 ms, with no errors and a clean
verification.

| Peak (sessions/s/event) | yesno seats sold | yesno hold p99 | yesno confirm p99 | PostgreSQL seats sold | PostgreSQL hold p99 | PostgreSQL confirm p99 |
|---|---|---|---|---|---|---|
| 300 | 16,357 | 4.2 ms | 4.1 ms | 16,361 | 4.1 ms | 4.2 ms |
| 600 | 31,227 | 6.6 ms | 4.7 ms | 31,213 | 38 ms | 44 ms |
| 900 | 45,116 | 4.3 ms | 4.3 ms | 44,869 | 4.5 s | 4.3 s |
| 1,200 | 58,730 | 4.7 ms | 4.9 ms | 58,062 | 11 s | 10 s |
| 1,500 | 70,608 | 5.6 ms | 5.6 ms | 68,272 | 16 s | 15 s |
| 2,000 | 88,251 | 6.0 ms | 6.6 ms | | | |
| 3,000 | 117,046 | 6.3 ms | 7.0 ms | | | |
| 4,500 | 144,792 | 237 ms | 259 ms | | | |

Highest rate kept up:

| | yesno 3bd9cda | yesno d1cecdb | PostgreSQL |
|---|---|---|---|
| sessions/s/event | 300 | **3,000** | 600 |

- **yesno keeps up at 5× the rate of PostgreSQL with stock settings** (1.3× once
  PostgreSQL is tuned). Its hold p50 stays between 1.8
  and 2.5 ms from 300 to 3,000 sessions/s/event, and its p99 stays under 7 ms.
  Beyond 600, PostgreSQL's queue grows without bound.
- **yesno's limit is CPU.** At 4,500, the yesnod container runs at its 4-CPU cap
  (p90 of samples 419%), and hold p99 rises to 237 ms.
- **Seats sold** follows demand while a backend keeps up. At 1,500, PostgreSQL
  refused 575 confirms because their holds had expired while queued; yesno
  refused none.
- **Every run** passed verification with zero oversold, phantom, lost or stuck
  seats.

### Cost of one operation (`cmd/rtt`, closed loop)

These are p50 latencies in milliseconds, ranged over the hold, confirm and
release probes in two runs of each variant. The 64-client column adds p99 in
parentheses.

| | 1 client | 16 clients | 64 clients p50 (p99) | ops/s at 64 |
|---|---|---|---|---|
| yesno conditional, affinity | 2.2–2.4 | 2.9–3.1 | 3.0–3.3 (5–8) | 8.9–10.4k |
| PostgreSQL functions | 1.7–2.6 | 2.0–2.7 | 2.4–2.7 (36–72) | 6.6–9.4k |
| yesno conditional, no affinity | 4.3–5.0 | 3.2–3.5 | 3.9–5.5 (10–31) | 5.7–6.8k |
| yesno saga (pre-d1cecdb path) | 6.1–8.1 | 5.9–6.6 | 5.8–7.9 (16–26) | 4.0–5.1k |

- **Unloaded, PostgreSQL is still a little faster per operation.** One fsynced
  stored-function call costs about the same as one yesno Apply, and PostgreSQL's
  p50 is usually the lower of the two, by up to about 0.6 ms.
- **Under concurrency, yesno has a much tighter tail.** At 64 clients its p99 is
  5–8 ms against PostgreSQL's 36–72 ms. That tail, not the median, is what makes
  PostgreSQL fall behind in the sweep. One exception on the yesno side is the
  first hold probe at 64 clients (`hold_pick1`), with a p99 of 14 ms and 19 ms
  in the two runs.
- **Affinity nearly halves single-client latency.** Without it, a hold's rows
  span shards, and an Apply that touches several shards is slower: a four-row
  Apply takes 3.9 ms at p50 against 2.4 ms when the rows share a shard.

The raw files are `results/rtt/ab/yesno-{cond-aff,cond,saga}-{1,2}.txt` and
`results/rtt/ab/postgres-func-q{1,2}.txt`. Runs under load are in
`results/rtt/ab/loaded/`.

### All four backends (yesno d1cecdb)

Every backend ran in turn on the quiet host. The report is
`results/four-d1cecdb/report.html`, and an earlier run under load is in
`results/four-d1cecdb-loaded/`.

#### 300 sessions/s per event

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 7944 | 684 | 16360 | 2.5 ms | 4.0 ms | 4.2 ms | 0 | 0 | yes |
| PostgreSQL | 7944 | 688 | 16364 | 2.5 ms | 4.1 ms | 4.3 ms | 0 | 0 | yes |
| MySQL | 7943 | 685 | 16361 | 4.3 ms | 9.1 ms | 8.2 ms | 0 | 0 | yes |
| SQLite | 5976 | 420 | 6839 | 14 s | 30 s | 30 s | 2606 | 0 | yes |

#### 1500 sessions/s per event

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 34013 | 3151 | 70600 | 2.3 ms | 5.7 ms | 6.9 ms | 0 | 0 | yes |
| PostgreSQL | 33594 | 1900 | 67622 | 2.0 s | 16 s | 15 s | 0 | 0 | yes |
| MySQL | 17935 | 1403 | 23697 | 28 s | 30 s | 30 s | 35004 | 0 | yes |
| SQLite | 9620 | 612 | 4797 | 30 s | 30 s | 30 s | 33982 | 0 | yes |

- **At 300 sessions/s/event,** yesnodb and PostgreSQL are tied (hold p99 4.0
  and 4.1 ms). MySQL also keeps up at about twice their latency. SQLite does not
  keep up.
- **At 1500 sessions/s/event,** only yesnodb keeps up. Its hold p99 is 5.7 ms,
  against 16 s for PostgreSQL and 30 s for MySQL. yesnodb sells the most seats
  and is the only backend that refuses no confirm on an expired hold. MySQL sells
  24k seats.
- **SQLite** caps out at about 400–600 fsynced commits/s through its single writer.
- **Every run** passed verification, with zero oversold, phantom, lost or stuck
  seats.

Before `d1cecdb` (yesno `3bd9cda`, saga mode, with PostgreSQL on the
multi-statement path) the picture was different (`results/3bd9cda-latest/report.html`):

- At 300 sessions/s/event, yesnodb was about 2× behind PostgreSQL on holds and
  confirms: hold p50 was 7.0 ms against 3.6 ms.
- At 1500, yesnodb sold the most seats (73k), but with a 30 s hold p99.

### Other scenarios at 1500 sessions/s per event (yesno d1cecdb vs PostgreSQL)

These ran on the quiet host. The reports are in `results/scen-d1cecdb/`, and
earlier runs under load are in `results/scen-d1cecdb-loaded/`.

| Scenario | Backend | Holds ok | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Verified |
|---|---|---|---|---|---|---|---|---|
| hot-seat | yesnodb | 26938 | 53705 | 1.9 ms | 4.5 ms | 4.7 ms | 0 | yes |
| hot-seat | PostgreSQL | 18630 | 28742 | 8.0 s | 30 s | 30 s | 14668 | yes |
| sellout-race | yesnodb | 72008 | 197989 | 0.5 ms | 5.9 ms | 10 ms | 0 | yes |
| sellout-race | PostgreSQL | 72015 | 197989 | 0.4 ms | 43 ms | 52 ms | 0 | yes |
| onsale-spike over HTTP | yesnodb | 34018 | 70602 | 2.5 ms | 5.0 ms | 5.5 ms | 0 | yes |
| onsale-spike over HTTP | PostgreSQL | 33614 | 69886 | 3.7 s | 8.3 s | 8.2 s | 0 | yes |

- **hot-seat** is the worst case for routing each event to one shard: every
  event is on sale at once, and 80% of sessions pick seats in the same front
  rows. yesnodb still keeps hold p99 at 4.5 ms and sells 87% more seats.
  PostgreSQL falls 30 s behind, and the load generator drops 42k of its
  arrivals.
- **In sellout-race,** both backends sell every event out at the same second,
  because demand sets the pace at this rate. The smallest event sells out in
  7 s and the largest in 19 s (99.9% of seats confirmed; the report has the
  per-event table). The difference is latency on the way: hold p99 is 5.9 ms
  against 43 ms. The hold p50 is under 1 ms because most attempts come after a
  section has sold out, and both backends reject those without writing.
- **Over HTTP** through `reservd`, the gap is the same as in direct mode. yesnodb
  adds a fraction of a millisecond at p50 for the HTTP hop and still keeps up.

## Tuning PostgreSQL and MySQL

The comparison above uses stock server settings and the textbook schema. To see
how much of the gap a DBA could close, PostgreSQL and MySQL were profiled where
they fall behind (`pg_stat_statements`, `performance_schema`) and then tuned.
Durability stayed the same: every commit is still fsynced, on the same 4 CPUs
and 8 GiB.

### What the profile showed

Both databases run out of CPU, not out of fsync. Most of the CPU goes to one
query: the per-section availability count that 10% of sessions run.

| | Rate (sessions/s/event) | Share of statement time | Mean per call |
|---|---|---|---|
| PostgreSQL | 900 | 74% | 31 ms |
| MySQL | 600 | 57% | 306 ms (38k rows read) |

The plan is already as good as an index can make it: an index-only scan over
the event's free seats, 6.8 ms for 50k entries on an idle server. Its cost is
proportional to the number of free seats. yesno answers the same question with
a bitmap cardinality, which costs nothing like that.

### What was tried

Each variant ran once at a rate just past the stock database's limit: 900 for
PostgreSQL and 600 for MySQL. The PostgreSQL pool-size and `commit_delay` /
`jit` / `wal_buffers` runs happened while another project's tests kept the load
average at 7–15. Read those rows as rough; the other rows ran on a quiet host.

| Variant | Hold p50 | Hold p99 | DB CPU p90 |
|---|---|---|---|
| PostgreSQL, stock | 288 ms | 5.0 s | 403% |
| + aggressive autovacuum (`deploy/compose.tuned.yaml`) | 2.9 ms | 410 ms | 404% |
| + pool of 8, 16 or 32 connections instead of 64 | no better, or worse | | |
| + `commit_delay`, `jit=off`, larger `wal_buffers` | no change | | |
| + free-seat counters (`UFR_SQL_AVAIL=counter`) | 2.3 ms | 3.9 ms | 151% |
| + counters and autovacuum | 2.3 ms | 3.8 ms | 154% |
| MySQL, stock | 8.8 s | 30 s | 404% |
| + pool of 16 connections | 327 ms | 4.9 s | 411% |
| + `performance_schema` and adaptive hash index off | no change | | |
| + larger log buffer, more I/O capacity, 4 buffer pool instances | no change | | |
| + stored procedures (`UFR_MYSQL_MODE=proc`) | no change | | |
| + free-seat counters | 5.0 ms | 9.6 ms | 263% |
| + counters and stored procedures | 4.5 ms | 9.3 ms | 222% |

- **Counters are what matter.** A per-section free count is kept in the same
  transaction as the seat change, so availability reads a few rows. It is a
  schema change, not a setting: denormalized state the application must keep
  right. The verifier and the conformance suite check, for every backend, that
  each section's reported availability matches its seats.
- **Aggressive autovacuum** is the one server setting that helps PostgreSQL. It
  matters while availability still counts seats: every seat update leaves a dead
  tuple and a stale index entry, since `status` is indexed and the update cannot
  be HOT. Once counters are in, it makes no difference at 900. At 3,000 and
  above, the runs without it were slightly better (see the sweep below), so it
  is optional.
- **Pool size** matters for stock MySQL only. With counters, a pool of 16 or 32
  becomes the bottleneck at 1,500 (hold p99 15.7 s and 3.4 s, against 21.5 ms
  with 64), so the tuned runs keep 64.

Each variant's result, report and server settings are in `results/tune-screen/`.

### Capacity sweep, tuned

The tuned configuration is PostgreSQL with counters and the autovacuum settings,
and MySQL with counters and stored procedures:

```sh
UFR_COMPOSE_OVERRIDE=deploy/compose.tuned.yaml UFR_SQL_AVAIL=counter UFR_MYSQL_MODE=proc \
  scripts/sweep.sh --peaks "300 600 900 1200 1500 2000 3000 3500 4000 4500" \
  --backends "yesno postgres mysql" --duration 20s
```

The report is `results/sweep-tuned/report.html`. Hold p99 by peak:

| Peak (sessions/s/event) | yesno | PostgreSQL, tuned | MySQL, tuned |
|---|---|---|---|
| 300 | 3.8 ms | 4.2 ms | 7.9 ms |
| 600 | 6.8 ms | 4.0 ms | 11 ms |
| 900 | 4.3 ms | 7.3 ms | 9.9 ms |
| 1,200 | 5.6 ms | 3.6 ms | 25 ms |
| 1,500 | 5.4 ms | 7.2 ms | 14 ms |
| 2,000 | 6.6 ms | 3.6 ms | 1.4 s |
| 3,000 | 6.7 ms | 52 ms | 7.4 s |
| 3,500 | 20 ms | 887 ms | |
| 4,000 | 60 ms | 2.1 s | |
| 4,500 | 239 ms | 3.9 s | 17 s |

Highest rate kept up:

| | Stock | Tuned |
|---|---|---|
| yesno | 3,000 (4,000 in this sweep) | (no tuning) |
| PostgreSQL | 600 | **3,000** |
| MySQL | ~300 | **1,500** |

- **Tuned, PostgreSQL keeps up at 5× its stock rate.** Up to 2,000 its latency
  matches yesno's, and in some runs is lower.
- **yesno still keeps up longer:** to 4,000 in this sweep, against PostgreSQL's
  3,000. Past 3,000 it degrades more gently: at 4,500, hold p99 is 239 ms
  against 3.9 s. Each peak ran once. In the earlier sweep yesno reached 3,000
  and was not run at 3,500 or 4,000, so its exact limit lies somewhere between
  3,000 and 4,500.
- **Without the autovacuum settings** (counters only, `results/sweep-tuned-noav`)
  PostgreSQL behaves the same: hold p99 is 3.7 ms at 2,000, 38 ms at 3,000 and
  3.2 s at 4,500.
- **Every run** passed verification, including the new availability check.

### hot-seat, tuned

At 1,500 sessions/s per event (`results/scen-tuned/hot-seat/`):

| Backend | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors |
|---|---|---|---|---|---|
| yesnodb (from the section above) | 53,705 | 1.9 ms | 4.5 ms | 4.7 ms | 0 |
| PostgreSQL, tuned | 53,652 | 1.9 ms | 14 ms | 6.8 ms | 0 |
| MySQL, tuned | 49,447 | 3.1 s | 23 s | 21 s | 282 |

Stock PostgreSQL sold 28,742 seats here, with a 30 s p99. Tuned, it sells as
many seats as yesno, and its hold p99 rises to 14 ms against yesno's 4.5 ms.
MySQL still falls behind when everyone wants the same rows.

### What is left of yesno's lead

- **The availability read.** yesno gets it from a bitmap, at no extra cost. SQL
  needs a denormalized counter that every write path must maintain.
- **Headroom and tail.** On the same 4 CPUs, yesno keeps up to a higher rate,
  and when overloaded its p99 grows to hundreds of milliseconds where
  PostgreSQL's grows to seconds.
- **Not raw speed at moderate load.** Below about 2,000 sessions/s per event,
  tuned PostgreSQL is as fast as yesno.

## Layout

```
cmd/reservd  cmd/spike  cmd/report
cmd/rtt             cost of one round / one store operation at fixed concurrency
internal/catalog    deterministic events / sections / seats
internal/store      Store interface; sqlstore/, yesno/, storetest/
internal/api        HTTP server + client (the client is itself a Store)
internal/workload   scenarios, open-loop driver, ledger, verifier, resource sampler
internal/metrics    HDR histograms, per-second timeline
deploy/             compose.yaml (postgres, mysql, yesnod; equal cpu/mem limits),
                    yesnod.toml, yesnod-affinity.toml (one shard per event),
                    compose.tuned.yaml (tuned PostgreSQL settings)
scripts/bench.sh    orchestration
scripts/sweep.sh    capacity sweep: bench.sh at several peaks, one report
```
