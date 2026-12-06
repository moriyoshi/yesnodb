# A soak: a leader, a read-serving standby and an archive sidecar, driven
# through steady writes and removes, leader restarts, failovers and archive
# restores, with a Python `set` per key as the oracle throughout.
#
# # What it is for
#
# The unit, oracle and crash layers each run for seconds. What only shows up
# over time -- space that grows under a steady live set, a standby that falls
# further behind, memory that is never given back, an archive that cannot be
# restored after the third restart -- needs the same operations repeated for
# hours. This file is that loop. Its default size runs in the ordinary
# scenario suite in seconds, so the loop itself cannot rot; the soak is the
# same file with large arguments, run on infrastructure, not in a gate.
#
# # The pass criteria, stated before the run
#
#   1. Every key on the leader equals the oracle after every cycle.
#   2. The standby serves the same contents once it reaches the leader's
#      version, every cycle.
#   3. A failover loses nothing: the leader is stopped only after the
#      standby has caught up, so the asynchronous-replication window is
#      empty by construction, and any loss is a bug rather than the
#      documented window.
#   4. An archive restore to the leader's version equals the oracle.
#   5. The live set is held at a fixed size, so the leader's allocated bytes
#      and this process's resident set must stop growing: over the last third
#      of the run neither may exceed its value over the middle third by more
#      than GROWTH_PCT. The first third is warm-up and is not compared.
#      Allocation is compared by its minimum, the floor a checkpoint leaves,
#      because its maximum is the preallocated log ( two 4 MiB files at the
#      default size ), which is constant and would hide a creeping image. The
#      resident set is compared by its maximum.
#
# Everything runs inside this process, so the resident set is the harness's
# and every node's together; only its trend is asserted.
#
# **And a restart here is a reopen inside one process**, which is not what a
# restarted `yesnod` does. A process that reopens a directory it has opened
# before strands the space that was free at that open -- neither reused nor
# punched, so that a container which outlived the previous instance cannot be
# overwritten ( the allocator's `punch_floor` ). A daemon opens once per process
# and strands nothing. Measured on 2026-12-06: restarting every second cycle
# grew the leader from 0.6 MiB to 38 MiB in 247 cycles, with 218 free slabs
# never reused, where the same run without restarts held 0.6 MiB for 300. So
# the allocation half of criterion 5 is asserted only when no node was
# reopened, and a soak of restart behaviour needs separate `yesnod` processes.
#
#   yesno-e2e --show-output --timeout 86400 \
#       --arg cycles=2000 --arg batch=20000 --arg window=2000000 --arg keys=16 \
#       --arg shards=8 e2e/scenarios/soak.py

CYCLES = yn_arg("cycles", 6)
BATCH = yn_arg("batch", 500)
WINDOW = yn_arg("window", 1500)
KEYS = yn_arg("keys", 3)
SHARDS = yn_arg("shards", 2)
RESTART_EVERY = yn_arg("restart_every", 2)
FAILOVER_EVERY = yn_arg("failover_every", 3)
RESTORE_EVERY = yn_arg("restore_every", 2)
GROWTH_PCT = yn_arg("growth_pct", 25)
# Ordinals are spaced so containers are arrays and bitmaps, not one run.
STRIDE = 7

assert WINDOW >= BATCH, "the live window must hold at least one batch"


# ---- nodes
#
# Every node gets replication and archive access before launch, because a
# standby is promoted with the configuration it was launched with, and the
# promoted node must be followable and archivable in its turn.
def configure(cfg):
    srv_control_admin(cfg, "all")
    srv_replication(cfg)
    srv_archive_access(cfg)
    srv_control_admin(cfg, "all")


def launch_leader(name):
    cfg = srv_config(name, shards=SHARDS, interval_secs=2)
    configure(cfg)
    return srv_launch(cfg)


def launch_standby(name, leader):
    cfg = srv_config(name, shards=SHARDS, interval_secs=2)
    configure(cfg)
    srv_follows(cfg, leader)
    srv_serve_reads(cfg)
    node = srv_launch(cfg)
    srv_follower_wait(node, "passes", 1, 60000)
    return node


def start_archive(leader, flight, term):
    archive = srv_archive_start(leader, "objects-" + str(term), "archive-work-" + str(term))
    # A base only becomes a recovery root once a checkpoint is observed, and a
    # checkpoint with nothing dirty is not one; a marker commit makes sure there
    # is something. On a restart within the same term the existing base is
    # replayed instead.
    marks.append(len(marks))
    assert flight_put(flight, [MARK], [marks[-1]]) == 1
    assert srv_checkpoint(leader) > 0
    srv_archive_wait(archive, "base_generation", 1, 60000)
    return archive


# ---- the oracle
#
# Key k holds ordinals lo[k] * STRIDE .. hi[k] * STRIDE in steps of STRIDE:
# each cycle inserts BATCH at the top and, once WINDOW is reached, removes
# BATCH from the bottom.
lo = [0] * KEYS
hi = [0] * KEYS
# One more key, outside the window, takes a marker per archive start.
MARK = KEYS
marks = []


def want(k):
    return [i * STRIDE for i in range(lo[k], hi[k])]


def write_cycle(flight):
    keys = []
    ords = []
    for k in range(KEYS):
        for i in range(hi[k], hi[k] + BATCH):
            keys.append(k)
            ords.append(i * STRIDE)
        hi[k] += BATCH
    assert flight_put(flight, keys, ords) == len(keys)
    keys = []
    ords = []
    for k in range(KEYS):
        drop = hi[k] - lo[k] - WINDOW
        if drop > 0:
            for i in range(lo[k], lo[k] + drop):
                keys.append(k)
                ords.append(i * STRIDE)
            lo[k] += drop
    if len(keys) > 0:
        assert flight_remove(flight, keys, ords) == len(keys)


def check(flight, who):
    for k in range(KEYS):
        got = flight_get(flight, k)
        w = want(k)
        assert got == w, (
            who + ": key " + str(k) + " has " + str(len(got)) + " ordinals, the oracle "
            + str(len(w)) + "; first differences "
            + str(sorted(set(got) ^ set(w))[:10])
        )
    assert flight_get(flight, MARK) == marks, who + ": the marker key differs"


def leader_version(flight):
    return flight_info(flight, 0)["version"]


def catch_up(standby, rf, version):
    for _ in range(600):
        if flight_info(rf, 0)["version"] >= version:
            return
        st = srv_follower_state(standby)
        assert st["halted"] is False, st
        srv_follower_wait(standby, "passes", st["passes"] + 1, 10000)
    raise RuntimeError("the standby never reached version " + str(version))


def archived_through(archive, term, version):
    for _ in range(120):
        windows = srv_restore_windows("objects-" + str(term))
        if len(windows) > 0 and max([w["end_version"] for w in windows]) >= version:
            return
        cursor = srv_archive_wait(archive, "cursor_total", 0, 5000)["cursor_total"]
        try:
            srv_archive_wait(archive, "cursor_total", cursor + 1, 5000)
        except ValueError:
            pass
    raise RuntimeError("the archive never reached version " + str(version))


# ---- the run
term = 0
names = [0]


def fresh(role):
    names[0] += 1
    return role + "-" + str(names[0])


leader_name = fresh("node")
leader = launch_leader(leader_name)
lf = srv_flight(leader)
standby_name = fresh("node")
standby = launch_standby(standby_name, leader)
rf = srv_flight(standby)
archive = start_archive(leader, lf, term)

samples = []
restarts = 0
failovers = 0
restores = 0
for cycle in range(1, CYCLES + 1):
    write_cycle(lf)
    check(lf, "leader")
    version = leader_version(lf)
    catch_up(standby, rf, version)
    check(rf, "standby")

    if cycle % RESTORE_EVERY == 0:
        archived_through(archive, term, version)
        target = "restore-" + str(cycle)
        report = srv_restore("objects-" + str(term), target, version)
        assert report["recovered"] == version, report
        db = db_open(target, shards=SHARDS)
        snap = db_snapshot(db)
        for k in range(KEYS):
            assert snap_load(snap, k) == want(k), "restore at cycle " + str(cycle) + ", key " + str(k)
        assert snap_load(snap, MARK) == marks, "restore at cycle " + str(cycle) + ", the marker key"
        snap_release(snap)
        db_close(db)
        restores += 1

    if cycle % FAILOVER_EVERY == 0:
        # The standby has every acknowledged commit (checked above), so a
        # promotion must lose nothing.
        srv_archive_stop(archive)
        flight_stop(lf)
        assert srv_stop(leader)["clean"] is True
        flight_stop(rf)
        srv_promote(standby)
        term += 1
        assert srv_term(standby) == term
        leader, leader_name = standby, standby_name
        lf = srv_flight(leader)
        check(lf, "promoted leader")
        # The old leader's directory is on an abandoned timeline; a new
        # standby starts from an empty one.
        standby_name = fresh("node")
        standby = launch_standby(standby_name, leader)
        rf = srv_flight(standby)
        archive = start_archive(leader, lf, term)
        failovers += 1
    elif cycle % RESTART_EVERY == 0:
        srv_archive_stop(archive)
        flight_stop(rf)
        assert srv_stop(standby)["clean"] is True
        flight_stop(lf)
        assert srv_stop(leader)["clean"] is True
        leader = launch_leader(leader_name)
        lf = srv_flight(leader)
        check(lf, "restarted leader")
        standby = launch_standby(standby_name, leader)
        rf = srv_flight(standby)
        assert srv_follower_state(standby)["rebootstraps"] == 0, (
            "a restarted standby rebuilt itself instead of resuming"
        )
        archive = start_archive(leader, lf, term)
        restarts += 1

    used = disk_usage(leader_name)["allocated"]
    rss = process_rss()
    samples.append((used, rss))
    print(
        "cycle " + str(cycle) + ": term " + str(term) + ", version " + str(version)
        + ", leader allocated " + str(used) + ", rss " + str(rss)
    )

srv_archive_stop(archive)
flight_stop(rf)
flight_stop(lf)
assert srv_stop(standby)["clean"] is True
assert srv_stop(leader)["clean"] is True

print(
    str(CYCLES) + " cycles: " + str(restarts) + " restarts, " + str(failovers)
    + " failovers, " + str(restores) + " restores"
)

# ---- criterion 5, over the whole run
#
# The resident set is glibc's figure, not the live heap: restores run on
# tokio's blocking pool, each of its ~60 threads keeps an arena, and a
# restore-heavy run creeps by tens of KiB per cycle with nothing retained
# ( profiled 2026-12-06 ). A creep past GROWTH_PCT is worth a heap profile
# before it is called a leak.
#
# Compared only when each third holds at least 30 cycles, because the floor
# is still settling before that: at the default batch and window, without
# reopens, it read 132 KiB at cycle 3, 464 KiB over cycles 31-60, and then
# 456-588 KiB through cycle 300. Allocation is skipped when a node was
# reopened in this process, for the reason the header gives.
third = CYCLES // 3
checks = [(1, "resident set", max)]
if restarts == 0 and failovers == 0:
    checks.append((0, "leader allocated bytes", min))
else:
    print("allocation trend not asserted: nodes were reopened in this process")
if third >= 30:
    for i, what, pick in checks:
        middle = pick([s[i] for s in samples[third : 2 * third]])
        last = pick([s[i] for s in samples[2 * third :]])
        assert last * 100 <= middle * (100 + GROWTH_PCT), (
            what + " kept growing: " + str(middle) + " in the middle third, "
            + str(last) + " in the last"
        )
