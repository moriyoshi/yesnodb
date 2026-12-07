# Two deployed `yesnod` processes in one guest, a leader and a read-serving
# standby that follows it over the control endpoint, driven through steady
# writes and removes, kills, promotions, rebuilt standbys and power cuts,
# with a Python list per key as the oracle.
#
# # Why this exists beside `e2e/scenarios/soak.py`
#
# That one replicates between nodes inside the harness process. Here each
# node is its own daemon under systemd, as deployed: the standby follows over
# TCP, a promotion is the operator guide's SIGUSR1, the old leader is fenced
# by stopping it and rejoins only after its data directory is emptied, and a
# power cut takes both processes and the guest kernel down at once.
#
# # The pass criteria, stated before the run
#
#   1. After every cycle the leader equals the oracle, and the standby reaches
#      it within the wait.
#   2. A promotion raises the term, and the new leader equals the oracle:
#      the scenario promotes only a standby it has seen caught up, so the
#      asynchronous-replication window is closed here by construction, not
#      measured.
#   3. A standby rebuilt from an empty directory reaches the oracle.
#   4. After a kill of either node, or a power cut, both equal the oracle.
#
# Node 0's data is on the LVM volume, node 1's on the guest's root
# filesystem; both are ext4 on virtio disks.
#
# Full-scale: --arg cycles=300 --arg batch=2000 --arg window=50000 --arg keys=6

CYCLES = yn_arg("cycles", 6)
BATCH = yn_arg("batch", 200)
WINDOW = yn_arg("window", 600)
KEYS = yn_arg("keys", 2)
FAILOVER_EVERY = yn_arg("failover_every", 3)
KILL_EVERY = yn_arg("kill_every", 2)
POWER_EVERY = yn_arg("power_every", 5)
STRIDE = 7

assert WINDOW >= BATCH, "the live window must hold at least one batch"
assert fs_prepare("lvm") == "lvm"
fs_node_configure(1, "follower", 0)
fs_node_start(1)

lo = [0] * KEYS
hi = [0] * KEYS
# Lists, not rebound names: the loop updates them in place.
leader = [0]
term = [fs_node_state(0)["term"]]


def want(k):
    return [i * STRIDE for i in range(lo[k], hi[k])]


def check(node, who):
    for k in range(KEYS):
        w = want(k)
        got = fs_await(node, k, w)
        assert got == w, (
            who + " ( node " + str(node) + " ): key " + str(k) + " has " + str(len(got))
            + " ordinals, the oracle " + str(len(w)) + "; first differences "
            + str(sorted(set(got) ^ set(w))[:10])
        )


def check_both(who):
    check(leader[0], who + ", leader")
    check(1 - leader[0], who + ", standby")


failovers = 0
kills = 0
cuts = 0
for cycle in range(1, CYCLES + 1):
    L = leader[0]
    for k in range(KEYS):
        assert fs_put(k, [i * STRIDE for i in range(hi[k], hi[k] + BATCH)], node=L) == BATCH
        hi[k] += BATCH
        drop = hi[k] - lo[k] - WINDOW
        if drop > 0:
            assert fs_remove(k, [i * STRIDE for i in range(lo[k], lo[k] + drop)], node=L) == drop
            lo[k] += drop
    assert fs_checkpoint(node=L) > 0
    check_both("cycle " + str(cycle))

    if cycle % POWER_EVERY == 0:
        fs_power_cut()
        check_both("after the power cut at cycle " + str(cycle))
        cuts += 1
    elif cycle % FAILOVER_EVERY == 0:
        F = 1 - L
        # Fence the old leader, then promote the standby, which the check
        # above saw caught up.
        fs_node_stop(L)
        t = fs_node_promote(F)
        assert t > term[0], "promotion kept term " + str(t) + ", was " + str(term[0])
        term[0] = t
        leader[0] = F
        check(F, "the new leader at cycle " + str(cycle))
        # The old leader rejoins only as a new standby, from empty.
        fs_node_wipe(L)
        fs_node_configure(L, "follower", F)
        fs_node_start(L)
        check(L, "the rebuilt standby at cycle " + str(cycle))
        state = fs_node_state(F)
        assert state["role"] == "leader" and state["term"] == t, str(state)
        failovers += 1
    elif cycle % KILL_EVERY == 0:
        # Alternate the victim: the leader on one kill, the standby the next.
        victim = L if kills % 2 == 0 else 1 - L
        fs_node_kill(victim)
        fs_node_start(victim)
        check_both("after killing node " + str(victim) + " at cycle " + str(cycle))
        kills += 1

print(
    str(CYCLES) + " cycles: " + str(failovers) + " failovers ( term " + str(term[0]) + " ), "
    + str(kills) + " kills, " + str(cuts) + " power cuts; leader is node " + str(leader[0])
)
fs_cleanup()
