# The archive in a long loop: a deployed `yesnod` churning a fixed live set,
# the real sidecar archiving it to Winterbaume S3 with a retention window and
# a base interval, and restore drills into a second `yesnod` in the same
# guest while the first and its sidecar keep running.
#
# # Why
#
# Every other archive scenario takes its bases by a route that only happens
# once or on a fault: the first checkpoint, a new term, or a WAL gap forced
# while the sidecar is down. A sidecar that simply keeps running never took
# another, so its archive was one base and every WAL object since, which a
# retention window could not reclaim and a restore had to replay from the
# start. `--base-interval` roots new bases as the archive runs; this is what
# shows that it does, that the window then holds the archive to a bounded
# size, and that what is left still restores.
#
# # The pass criteria, stated before the run
#
#   1. After every cycle the archive catches up with the leader: its cursor
#      total reaches the leader's WAL end.
#   2. Every restore drill, taken from the archive's newest state while the
#      sidecar keeps writing and reclaiming, starts and reads exactly the
#      oracle as of the last acknowledged batch.
#   3. New bases are rooted while the sidecar runs, and the first base is
#      reclaimed while writes go on: the loop runs past CYCLES until it is,
#      and fails at four times CYCLES. Once the writes stop, reclamation
#      brings the archive down to one base, the newest, within KEEP_SECS
#      plus a few passes: every other
#      base falls below the window, and the newest stays as its root.
#      Converging is the claim, not a count held at every instant: how many
#      bases are on the store mid-run depends on how far the passes lag, and
#      they lag further while a capture holds them off or a restore drill
#      shares the store.
#   4. Over the last third of the run the object count does not exceed its
#      maximum over the middle third by more than GROWTH_PCT. Compared only
#      when each third holds at least 30 cycles.
#
# ZFS, whose snapshot provider the sidecar's server-mode capture uses.
# Full-scale:
#
#   --arg cycles=300 --arg batch=2000 --arg window=20000 --arg keys=4
#
# The gate runs 60 cycles, too few for criterion 4, which the full scale runs.

CYCLES = yn_arg("cycles", 60)
BATCH = yn_arg("batch", 200)
WINDOW = yn_arg("window", 600)
KEYS = yn_arg("keys", 2)
RESTORE_EVERY = yn_arg("restore_every", 15)
BASE_SECS = yn_arg("base_secs", 4)
KEEP_SECS = yn_arg("keep_secs", 12)
GROWTH_PCT = yn_arg("growth_pct", 25)
STRIDE = 5

assert WINDOW >= BATCH, "the live window must hold at least one batch"
assert KEEP_SECS > BASE_SECS, "the window must span more than one base interval"
assert fs_prepare("zfs") == "zfs"
assert fs_archive_start(retention_secs=KEEP_SECS, base_interval_secs=BASE_SECS) == "winterbaume"

lo = [0] * KEYS
hi = [0] * KEYS


def want(k):
    return [i * STRIDE for i in range(lo[k], hi[k])]


def check(who, node):
    for k in range(KEYS):
        got = fs_get(k, node=node)
        w = want(k)
        assert got == w, (
            who + ": key " + str(k) + " has " + str(len(got)) + " ordinals, the oracle "
            + str(len(w)) + "; first differences " + str(sorted(set(got) ^ set(w))[:10])
        )


# The first base, from the first checkpoint.
assert fs_put(0, [0]) == 1
hi[0] = 1
assert fs_checkpoint() > 0
first = fs_archive_wait("base_generation", 1, 180000)
assert first["base_ready"] is True, first
first_manifests = [o for o in fs_archive_objects() if o.endswith("/manifest.pb")]
assert len(first_manifests) == 1, first_manifests

most_manifests = 0
samples = []
drills = 0
first_gone = False
cycle = 0
# The set number of cycles, then on until the first base is reclaimed. How
# many cycles that takes depends on how fast this host runs one: the first
# base can go only once the window has passed the second, which is rooted
# BASE_SECS after it, so a quick host reaches the end of the set before then.
while cycle < CYCLES or not first_gone:
    cycle += 1
    assert cycle <= 4 * CYCLES, (
        "the first base outlived " + str(cycle - 1) + " cycles of writes: " + first_manifests[0]
    )
    for k in range(KEYS):
        assert fs_put(k, [i * STRIDE for i in range(hi[k], hi[k] + BATCH)]) == BATCH
        hi[k] += BATCH
        drop = hi[k] - lo[k] - WINDOW
        if drop > 0:
            assert fs_remove(k, [i * STRIDE for i in range(lo[k], lo[k] + drop)]) == drop
            lo[k] += drop
    assert fs_checkpoint() > 0
    check("cycle " + str(cycle), 0)

    end = fs_wal_end()
    state = fs_archive_wait("cursor_total", end, 120000)
    objects = fs_archive_objects()
    manifests = len([o for o in objects if o.endswith("/manifest.pb")])
    samples.append(len(objects))
    print(
        "cycle " + str(cycle) + ": base generation " + str(state["base_generation"]) + ", "
        + str(manifests) + " manifests, " + str(len(objects)) + " objects, WAL end " + str(end)
    )
    most_manifests = max(most_manifests, manifests)
    first_gone = first_gone or first_manifests[0] not in objects

    if cycle % RESTORE_EVERY == 0:
        drill = fs_archive_restore_node(1)
        assert drill["shards"] == 1, drill
        check("the restore drill at cycle " + str(cycle), 1)
        fs_node_stop(1)
        drills += 1

final = fs_archive_wait("cursor_total", fs_wal_end(), 120000)
print(
    str(cycle) + " cycles: " + str(drills) + " restore drills, base generation "
    + str(final["base_generation"]) + ", at most " + str(most_manifests) + " base manifests held"
)
assert final["base_generation"] >= 3, (
    "no base was rooted while the sidecar ran: generation " + str(final["base_generation"])
)
# Writes have stopped, so no base is coming: the window drains to its root.
assert fs_archive_bases(1, (KEEP_SECS * 4 + 30) * 1000) == 1

third = CYCLES // 3
if third >= 30:
    middle = max(samples[third : 2 * third])
    last = max(samples[2 * third :])
    assert last * 100 <= middle * (100 + GROWTH_PCT), (
        "archive objects kept growing: " + str(middle) + " in the middle third, " + str(last)
        + " in the last"
    )

assert fs_archive_stop() is True
assert fs_cleanup() is True
