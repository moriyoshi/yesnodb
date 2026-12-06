# A soak of one deployed `yesnod`: a fixed live set churned through inserts
# and removes, with the daemon killed and restarted and the guest's power cut
# on schedules, the data directory's allocation and the daemon's resident set
# sampled every cycle, and a Python list per key as the oracle.
#
# # Why this exists beside `e2e/scenarios/soak.py`
#
# That one runs its nodes inside the harness process, so a restart there is a
# reopen within one process, and a process that reopens a directory strands the
# space that was free at that open by design ( the allocator's `punch_floor` ).
# Here every restart is a new `yesnod` process, which is the case production
# has: a daemon opens its directory once per process, and space freed before a
# restart must be reusable after it. The resident set is the daemon's alone.
#
# # The pass criteria, stated before the run
#
#   1. Every key equals the oracle after every cycle, after every restart and
#      after every power cut ( nothing here is acknowledged and then lost: each
#      batch is a separate request that returned before the cut ).
#   2. The live set is fixed, so the data directory's allocated bytes and
#      `yesnod`'s resident set must stop growing: over the last third of the
#      run neither may exceed its value over the middle third by more than
#      GROWTH_PCT, allocation by its minimum ( the preallocated log swings the
#      maximum ) and the resident set by its maximum. A restart resets the
#      resident set, so it is sampled before each restart as well.
#   Compared only when each third holds at least 30 cycles.
#
# ext4 on LVM, the conventional deployment. Full-scale:
#
#   --arg cycles=600 --arg batch=5000 --arg window=200000 --arg keys=8

CYCLES = yn_arg("cycles", 6)
BATCH = yn_arg("batch", 300)
WINDOW = yn_arg("window", 900)
KEYS = yn_arg("keys", 3)
RESTART_EVERY = yn_arg("restart_every", 2)
POWER_EVERY = yn_arg("power_every", 5)
GROWTH_PCT = yn_arg("growth_pct", 25)
STRIDE = 7

assert WINDOW >= BATCH, "the live window must hold at least one batch"
assert fs_prepare("lvm") == "lvm"

lo = [0] * KEYS
hi = [0] * KEYS


def want(k):
    return [i * STRIDE for i in range(lo[k], hi[k])]


def check(who):
    for k in range(KEYS):
        got = fs_get(k)
        w = want(k)
        assert got == w, (
            who + ": key " + str(k) + " has " + str(len(got)) + " ordinals, the oracle "
            + str(len(w)) + "; first differences " + str(sorted(set(got) ^ set(w))[:10])
        )


samples = []
restarts = 0
cuts = 0
for cycle in range(1, CYCLES + 1):
    for k in range(KEYS):
        assert fs_put(k, [i * STRIDE for i in range(hi[k], hi[k] + BATCH)]) == BATCH
        hi[k] += BATCH
        drop = hi[k] - lo[k] - WINDOW
        if drop > 0:
            assert fs_remove(k, [i * STRIDE for i in range(lo[k], lo[k] + drop)]) == drop
            lo[k] += drop
    assert fs_checkpoint() > 0
    check("cycle " + str(cycle))

    usage = fs_disk_usage()
    used = usage["allocated"]
    rss = fs_server_rss()
    samples.append((used, rss))
    print(
        "cycle " + str(cycle) + ": allocated " + str(used) + ", yesnod rss " + str(rss)
        + ", control journal " + str(usage["journal_bytes"])
    )

    if cycle % POWER_EVERY == 0:
        fs_power_cut()
        check("after the power cut at cycle " + str(cycle))
        cuts += 1
    elif cycle % RESTART_EVERY == 0:
        fs_crash_server()
        fs_restart_server()
        check("after the restart at cycle " + str(cycle))
        restarts += 1

print(str(CYCLES) + " cycles: " + str(restarts) + " restarts, " + str(cuts) + " power cuts")

third = CYCLES // 3
if third >= 30:
    for i, what, pick in [(0, "allocated bytes", min), (1, "yesnod resident set", max)]:
        middle = pick([s[i] for s in samples[third : 2 * third]])
        last = pick([s[i] for s in samples[2 * third :]])
        assert last * 100 <= middle * (100 + GROWTH_PCT), (
            what + " kept growing: " + str(middle) + " in the middle third, "
            + str(last) + " in the last"
        )

fs_cleanup()
