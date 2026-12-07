# Lose a drive's volatile write cache at many points in a write stream, and
# check that recovery keeps every commit the server acknowledged.
#
# `power_loss.py` cuts QEMU, and what QEMU had written lives on in the host's
# page cache, so it models a device that keeps everything it was handed. A
# real drive with a write cache promises only what a flush or a FUA write
# made durable; anything else it was handed may or may not be on the medium,
# in any combination. This builds those states.
#
# # How
#
# The data disk runs under `dm-log-writes`, which records every write, flush
# and FUA it receives, in completion order, on a second disk. After every
# acknowledged batch the scenario drops a mark into the log: the batch's
# flush completed before its acknowledgement did, so it is in the log before
# the mark. When the run ends, `fs_logwrites_replay( point, keep )` rebuilds
# the device as a power loss after the first `point` entries could have left
# it: every entry before the last flush, every FUA write, and of the writes no
# flush had yet covered, all of them ( "all" ), none ( "none" ), or a subset
# drawn from a seed ( "random" ). A guest boots on that device, mounts it, and
# starts `yesnod`, which must recover.
#
# # The pass criteria, stated before the run
#
#   1. The filesystem mounts and `yesnod` starts on every state.
#   2. Every batch acknowledged before the point is there.
#   3. Nothing is there that was not sent before the point: at most the batch
#      whose put was in flight may be partly or wholly present.
#
# Points are taken just before flushes, where the most writes are in the
# cache, and just after acknowledgements, where criterion 2 is tightest.
#
# Every filesystem `power_loss.py` runs on: ext4, then ZFS and Btrfs, which
# decide in their own transaction machinery what a flush makes durable.
#
# Full-scale: --arg batches=40 --arg points=40

BATCHES = yn_arg("batches", 12)
BATCH = yn_arg("batch", 40)
POINTS = yn_arg("points", 8)
KEY = 7
STRIDE = 3

def cache_states(backend):
    assert fs_prepare(backend) == backend
    fs_logwrites_mark("ready")
    batches = []
    for b in range(BATCHES):
        ordinals = [(b * BATCH + i) * STRIDE for i in range(BATCH)]
        assert fs_put(KEY, ordinals) == BATCH
        fs_logwrites_mark("acked-" + str(b))
        batches.append(ordinals)
        # Halfway, a checkpoint: page-store writes and log reclamation are in
        # the stream too, and later states recover from the page store.
        if b == BATCHES // 2:
            assert fs_checkpoint() > 0
            fs_logwrites_mark("checkpointed")
    log = fs_logwrites_stop()

    marks = {}
    for i in range(len(log)):
        if log[i].startswith("m:"):
            marks[log[i][2:]] = i
    ready = marks["ready"]
    acked_at = [marks["acked-" + str(b)] for b in range(BATCHES)]
    flushes = [i for i in range(ready, len(log)) if not log[i].startswith("m:") and "F" in log[i]]
    kinds = {}
    for e in log[ready:]:
        k = "mark" if e.startswith("m:") else e
        kinds[k] = kinds.get(k, 0) + 1
    print(
        backend + ": " + str(len(log)) + " log entries, " + str(len(log) - ready) + " after the daemon started, by kind: "
        + str(sorted(kinds.items()))
    )
    assert len(flushes) > 0, "no flush after the daemon started"

    # Half the points just before a flush ( entries[:point] stops short of it, so
    # everything it would have covered is in the cache ), at the flushes with the
    # most writes waiting on them: the daemon flushes every commit, so most
    # flushes cover one or two writes, and the cache's choices matter only where
    # it held many. Two in three keep a random subset, the rest keep everything.
    # The other half just after an acknowledgement's mark, keeping nothing.
    waiting = []
    previous = ready
    for f in flushes:
        queued = len([e for e in log[previous + 1 : f] if "W" in e and "U" not in e])
        waiting.append((-queued, f))
        previous = f
    points = []
    half = min(POINTS // 2, len(flushes))
    k = 0
    for queued, f in sorted(waiting)[:half]:
        points.append((f, "all" if k % 3 == 2 else "random", k))
        k += 1
    for k in range(POINTS - POINTS // 2):
        b = (k * (BATCHES - 1)) // max(POINTS - POINTS // 2 - 1, 1)
        points.append((acked_at[b] + 1, "none", k))

    for point, keep, seed in points:
        state = fs_logwrites_replay(point, keep, seed)
        got = set(fs_get(KEY))
        acked = set()
        sent = set()
        for b in range(BATCHES):
            if acked_at[b] < point:
                acked |= set(batches[b])
            # A batch's put starts after the previous batch's mark.
            if b == 0 or acked_at[b - 1] < point:
                sent |= set(batches[b])
        where = backend + " point " + str(point) + " ( " + keep + " )"
        lost = acked - got
        assert len(lost) == 0, where + ": acknowledged and lost: " + str(sorted(lost)[:20])
        phantom = got - sent
        assert len(phantom) == 0, where + ": never sent, yet present: " + str(sorted(phantom)[:20])
        print(
            where + ": " + str(state["durable"]) + " durable, " + str(state["kept"]) + " of "
            + str(state["volatile"]) + " cached writes kept; " + str(len(acked)) + " acknowledged, "
            + str(len(got)) + " present"
        )
        fs_cleanup()


for fs in ["ext4", "zfs", "btrfs"]:
    cache_states("logwrites-" + fs)
