# Reclaim archive objects under a retention window against the conditional
# object-store path, and prove the writer lease fences the sweep.
#
# `pitr_retention.py` proves reclamation on `file://`, and a local archive
# takes the writer lease with a kernel file lock rather than a conditional
# put. Here the real sidecar runs in the guest against Winterbaume S3, where
# the lease is created and renewed with `PutMode::Create` / `PutMode::Update`
# and a takeover is a refused precondition. Objects are counted through the S3
# endpoint, so a sweep that deletes nothing fails the count and not just a
# sidecar's own report.
#
# A second base generation is needed, and the only way to get one is the path
# production takes: commit past the leader's hard WAL cap while the sidecar is
# down, so its reconnect cannot bridge the gap and must re-root.

# Long enough that the second base is still inside the window while the lease
# is taken over, short enough that the sweep follows within seconds.
WINDOW = 8

assert fs_prepare("zfs", wal_cap=32768) == "zfs"
assert fs_archive_start(retention_secs=WINDOW) == "winterbaume"

want_42 = {1, 5, 9}
assert fs_put(42, sorted(want_42)) == len(want_42)
assert fs_checkpoint() > 0
first = fs_archive_wait("base_generation", 1, 180000)
assert first["base_ready"] is True, first

want_42.add(13)
assert fs_put(42, [13]) == 1
fs_archive_wait("cursor_total", first["cursor_total"] + 1, 60000)

# A point that exists only while the first base does. The base's own checkpoint
# time is the unambiguous one: it is below the second base's whatever the clocks
# have done, so nothing can round forward to it once the first base is gone.
windows = fs_archive_windows()
assert len(windows) == 1, windows
t_old = windows[0]["checkpoint_time"]
assert t_old != "unstamped", windows

# Force the retention gap while the sidecar is down.
assert fs_archive_stop() is True
for i in range(3):
    ordinals = []
    for j in range(6000):
        ordinals.append(j * 11 + i)
    assert fs_put(900 + i, ordinals) == len(ordinals)
assert fs_checkpoint() > 0
assert fs_archive_start(retention_secs=WINDOW) == "winterbaume"
second = fs_archive_wait("base_generation", first["base_generation"] + 1, 180000)
assert second["base_ready"] is True, second

# Both bases are on the store and inside the window, so a sweep has nothing to
# remove yet. This is the listing a later sweep is measured against.
before = fs_archive_objects()
manifests_before = [k for k in before if k.endswith("/manifest.pb")]
assert len(manifests_before) == 2, manifests_before

# Another writer takes the lease. The sidecar's next renewal is a conditional
# put against a version that no longer exists, and it must be refused: the
# reclaiming pass renews before it deletes, so a fenced sidecar reclaims
# nothing, and the lease loop then ends the process. Without the fence the
# first base would be removed within a few seconds of the window closing, so
# the objects still being there afterwards is the result and not an accident.
fs_archive_fence()
fenced = ""
try:
    fs_archive_wait("cursor_total", 1000000000000, 90000)
except RuntimeError as e:
    fenced = str(e)
assert "fenced by another owner" in fenced, fenced
held = fs_archive_objects()
for key in before:
    assert key in held, ("a fenced sidecar deleted " + key, held)

# The foreign lease was written already expired, so a new sidecar replaces it
# by compare-and-swap rather than waiting, and it is the one that reclaims.
assert fs_archive_start(retention_secs=WINDOW) == "winterbaume"
want_7 = {3, 17}
assert fs_put(7, sorted(want_7)) == len(want_7)
fs_archive_wait("cursor_total", second["cursor_total"] + 1, 60000)

after = fs_archive_swept(len(before), 90000)
assert len(after) < len(before), (len(before), len(after))
gone = []
for key in before:
    if key not in after:
        gone.append(key)
assert len(gone) > 0, gone
manifests = [k for k in after if k.endswith("/manifest.pb")]
assert len(manifests) == 1, manifests
assert manifests[0] in manifests_before, (manifests, manifests_before)
assert manifests[0] not in gone, gone
assert fs_archive_stop() is True

# The window that survived still restores, through the shipped restore and to a
# wall-clock instant the sweep did not touch.
windows = fs_archive_windows()
assert len(windows) == 1, windows
assert windows[0]["base_generation"] == second["base_generation"], windows
t_new = windows[0]["end_time"]
assert t_new != "unstamped", windows

# And the point reclamation removed fails, saying so, rather than rounding
# forward to the base that is left. It is tried first because a failed restore
# leaves the daemon stopped and the successful one starts it again.
gone_ok = False
try:
    fs_archive_restore(t_old)
except RuntimeError as e:
    gone_ok = True
    assert "no base checkpoint at or below" in str(e), str(e)
assert gone_ok, "a reclaimed target must fail, not round forward to a later base"

restored = fs_archive_restore(t_new)
assert restored["base_generation"] == second["base_generation"], restored
assert restored["shards"] == 1, restored
assert fs_get(42) == sorted(want_42)
assert fs_get(7) == sorted(want_7)
for i in range(3):
    expected = []
    for j in range(6000):
        expected.append(j * 11 + i)
    assert fs_get(900 + i) == expected, i

assert fs_cleanup() is True
