# Cut the guest's power while a host-side writer commits, boot it again on the
# same disks, and check that every commit the server acknowledged survived.
#
# `fs_crash_server` kills yesnod and leaves the guest kernel running, and with
# it every write still in its page cache, so a missing flush cannot fail it.
# Here the guest kernel dies with QEMU: a commit yesnod acknowledged before its
# bytes reached the disk is lost, and the comparison below names it. What it
# cannot show is a drive that reorders or drops its own write cache, because
# QEMU's writes land in the host's page cache, which outlives the cut;
# `device_cache.py` builds those states from a log of the device's writes.
#
# Every backend the gate boots: ext4 on LVM, the conventional filesystem a
# default deployment most likely runs on, then ZFS and Btrfs, whose
# copy-on-write transaction groups decide on their own what a flush makes
# durable. Each round cuts at a different point in the write stream, and the
# second runs behind a checkpoint, so recovery starts from the page store
# rather than from an empty one.
#
# Full-scale: --arg rounds=10

ROUNDS = yn_arg("rounds", 3)
KEY = 7


def cut_rounds(backend):
    assert fs_prepare(backend) == backend
    survived = set()
    next_ordinal = 0
    for n in range(ROUNDS):
        next_ordinal, survived = cut_round(backend, n, next_ordinal, survived)
    fs_cleanup()


def cut_round(backend, n, next_ordinal, survived):
    if n == 1:
        assert fs_checkpoint() > 0
    fs_writer_start(KEY, start=next_ordinal)
    # Different cut points per round: the writer is still committing when
    # the power goes, so the cut lands inside a group commit, not after it.
    fs_writer_wait(40 + 60 * n)
    fs_power_cut()
    report = fs_writer_stop()
    acked = set(report["acked"])
    attempted = report["attempted"]
    got = set(fs_get(KEY))

    lost = acked - got
    assert len(lost) == 0, backend + ": acknowledged and lost: " + str(sorted(lost)[:20])
    lost_earlier = survived - got
    assert len(lost_earlier) == 0, backend + ": lost from an earlier round: " + str(sorted(lost_earlier)[:20])
    # Nothing may appear that was never sent. Unacknowledged ordinals in this
    # round's range may or may not survive; both are correct.
    allowed = survived | set(range(next_ordinal, attempted))
    phantom = got - allowed
    assert len(phantom) == 0, backend + ": never sent, yet present: " + str(sorted(phantom)[:20])

    in_doubt = len(got) - len(survived) - len(acked)
    print(
        backend + " round " + str(n) + ": " + str(len(acked)) + " acknowledged, "
        + str(attempted - next_ordinal) + " sent, " + str(in_doubt)
        + " unacknowledged kept, writer stopped on: " + str(report["error"])
    )
    return attempted, got


for backend in ["lvm", "zfs", "btrfs"]:
    cut_rounds(backend)
