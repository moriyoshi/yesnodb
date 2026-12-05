# Cut the guest's power while a host-side writer commits, boot it again on the
# same disks, and check that every commit the server acknowledged survived.
#
# `fs_crash_server` kills yesnod and leaves the guest kernel running, and with
# it every write still in its page cache, so a missing flush cannot fail it.
# Here the guest kernel dies with QEMU: a commit yesnod acknowledged before its
# bytes reached the disk is lost, and the comparison below names it. What it
# cannot show is a drive that reorders or drops its own write cache, because
# QEMU's writes land in the host's page cache, which outlives the cut.
#
# ext4 on LVM, the conventional filesystem a default deployment most likely
# runs on. Each round cuts at a different point in the write stream, and the
# second runs behind a checkpoint, so recovery starts from the page store
# rather than from an empty one.
#
# Full-scale: --arg rounds=10

ROUNDS = yn_arg("rounds", 3)
KEY = 7

assert fs_prepare("lvm") == "lvm"

survived = set()
next_ordinal = 0
for n in range(ROUNDS):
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
    assert len(lost) == 0, "acknowledged and lost: " + str(sorted(lost)[:20])
    lost_earlier = survived - got
    assert len(lost_earlier) == 0, "lost from an earlier round: " + str(sorted(lost_earlier)[:20])
    # Nothing may appear that was never sent. Unacknowledged ordinals in this
    # round's range may or may not survive; both are correct.
    allowed = survived | set(range(next_ordinal, attempted))
    phantom = got - allowed
    assert len(phantom) == 0, "never sent, yet present: " + str(sorted(phantom)[:20])

    in_doubt = len(got) - len(survived) - len(acked)
    print(
        "round " + str(n) + ": " + str(len(acked)) + " acknowledged, "
        + str(attempted - next_ordinal) + " sent, " + str(in_doubt)
        + " unacknowledged kept, writer stopped on: " + str(report["error"])
    )
    survived = got
    next_ordinal = attempted

fs_cleanup()
