# Shared checkpoints on object storage

This experimental Rust library serves one writer and multiple independent readers. The default build needs only object storage for sharing snapshots. The optional `wal` feature adds group commit with either direct object storage or a durable KV tail. The existing server and its configuration are unchanged.

## Publishing and reading

Supply an `Arc<dyn object_store::ObjectStore>` to `Repository::new`. For S3, build it with `object_store::aws::AmazonS3Builder` and configure the endpoint and credentials in the calling application. Use a dedicated, nonempty prefix per database, and a stable, globally unique database name. Keep the same bucket, prefix and name across restarts.

The crate documentation has a runnable example. To publish from a local `Db`, acquire a publisher with a strictly higher, externally authorized term. Publish a snapshot from that database. The caller owns the association between the local database and the remote name. The claim fences earlier publishers immediately. Automatic leader election is outside the library. A new publisher can repack data or repair damaged snapshot objects with `compact` from a trusted snapshot.

Readers need GET access to HEAD and objects-v1 only. Open `reader` for manual refresh or `refreshing` for demand-driven checks. A one-second interval and publication every two seconds are starting points for testing. Scheduling publication is the caller's responsibility. Refresh checks the pointer and fetches the manifest pages that changed. Payloads are validated on demand. A query should keep one view throughout. If refresh fails after expiry the call returns an error. An unchanged pointer cannot tell a reader whether the writer is still advancing.

Use `contains`, `cardinality` or `load` on the view. Loaded sets support ordinary yesno set operations. The default cache retains up to 16 MiB of segment bytes per repository and its clones. In-flight downloads, returned sets and manifest metadata consume additional memory. A budget below 4 MiB selects direct range reads.

## Optional remote WAL

Enable `yesno-object/wal`. Reserve the bucket's `wal/` namespace and use a separate nonempty database prefix. Use a stable database name unique across the bucket and any shared KV service. Choose the same mode and storage locations on every restart. Snapshot readers need no WAL credentials.

| Mode | Create and recover | Storage |
|---|---|---|
| Direct objects | `create_object_writer`, `recover_object_writer` | Immutable objects under the database's `wal-direct-v1` directory and one conditional root object under `wal/control-v1`. No separate KV service. |
| Single-key KV | `create_writer`, `recover_writer` | FileKv or ObjectKv stores one value per shard and a separate commit root. Offloaded segments live under `wal-segment-v1` in the database prefix. |
| Transactional KV | `create_writer`, `recover_writer` | RedisKv or another atomic multi-key adapter appends binary tails and switches the root in one transaction. Offloaded objects live under `wal-tail-v1` in the database prefix. |

`ObjectKv` uses conditional writes under a separate prefix. `FileKv` is a local reference adapter and loses the tail if its disk is lost. All modes require a private work directory for disposable local files and store native recovery images in `wal-base-v1` under the database prefix.

## Redis through the generic KV interface

Enable `yesno-object/redis` and depend on `yesno-blob` with its `redis` feature. The feature includes WAL support. Given a Redis URL, a stable exclusive namespace, an authorized term and a work directory, create a writer once.

```rust
use std::sync::Arc;
use yesno_blob::RedisKv;

let kv = Arc::new(RedisKv::connect(redis_url, "orders").await?);
let writer = repo.create_writer(term, 4, kv, work).await?;
let group = writer.grouped(Default::default())?;
```

After a failure reconnect to the same durable primary and namespace and call `repo.recover_writer(higher_term, kv, work)`. Only the WAL uses Redis. Snapshot readers and publication require no Redis credentials. New writers select the tail format from `Kv::capabilities`. An existing root retains its format. A transactional root refuses a CAS-only adapter before claiming publication.

- Use a dedicated standalone Redis 7.2 or later primary with `appendonly yes`, `appendfsync always`, `no-appendfsync-on-rewrite no`, `maxmemory-policy noeviction` and the standard 512 MiB or larger bulk limit. Keep these settings fixed. Do not expire keys. Startup checks configuration, role and WAITAOF. The adapter needs permission for these checks and the selected mode below. Use a trusted local socket or protected network. Use `rediss://` for TLS with system trust roots.
- `RedisKv::connect` uses native Redis commands by default. Grant `CONFIG GET`, `INFO`, `WAITAOF`, `GET`, `EXISTS`, `GETRANGE`, `STRLEN`, `SET`, `APPEND`, `DEL`, `WATCH`, `MULTI`, `EXEC` and `DISCARD` for the appropriate operations and namespace. Scripting can be disabled. The first round trip watches every participating key, checks the predicates and append lengths, and opens the transaction. The second sends the mutations, executes them and checks local AOF synchronization.
- `RedisKv::connect_with_lua` opts into one round trip for writes using `EVAL` and `WAITAOF`. This mode needs scripting permission. Both modes use native transactional reads, share one storage format and can take over from each other without migration.
- Connect directly to the primary. Do not route commands through a proxy that might switch sockets or replay requests. Calls on one handle serialize. A cancelled or failed transaction or atomic read can close the handle. Reconnect and recover after an uncertain write. Never infer failure from a missing acknowledgment. Redis cannot roll back runtime errors within a transaction, so keep key types, configuration and permissions stable.
- For standalone mode, Redis Cluster, automatic promotion and restoring an older Redis image under a live database are unsupported. A stale Redis copy can lose acknowledged versions or undo fencing. Local AOF synchronization does not protect against loss of the Redis host and disk.
- Each shard buffers less than 256 KiB of raw tail data in Redis and keeps a local copy for checksums and offload. Provision memory well above this total for the root, script arguments, large groups, rewrites and takeover. A full primary refuses whole groups without damage, but it also blocks recovery until it has room. If its disk fills up, Redis exits without acknowledging. Free space, restart it and recover. A group reaching the tail threshold uploads and verifies immutable objects before switching the root and retiring the tail. This requires object storage to be available. If a failed commit or manual offload poisons the writer, recover before resuming.

Run `./scripts/gate-redis.sh` with Docker and OpenSSL to test native commands with scripting disabled, optional Lua writes, cross-mode takeover, policy rejection, full memory, and recovery after a Redis process kill or a full disk during writes.

## Amazon MemoryDB durability

The experimental MemoryDB mode uses the same `redis` feature and generic KV interface. Supply a verified `rediss://` cluster endpoint with database zero and an exclusive namespace.

```rust,ignore
let kv = Arc::new(RedisKv::connect_memorydb(memorydb_url, "orders").await?);
let writer = repo.create_writer(term, shards, kv, work).await?;
```

Use **single-Region MemoryDB 7 or later**. The operator must verify that the cluster is outside any [Multi-Region configuration](https://docs.aws.amazon.com/memorydb/latest/devguide/multi-region.html). The endpoint alone cannot establish this. Keep the eviction policy at `noeviction`, forbid TTLs and reserve memory for takeover. Use a fresh namespace. Standalone Redis data has a different key prefix and switching constructors does not migrate it.

Each namespace maps to one Redis hash slot, including all WAL shards and the commit root. On open the client discovers the slot owner, requires a MemoryDB DNS name and verified TLS for both connections, checks primary role and memory policy, then writes and deletes a unique probe. A failed open may leave a probe key. Grant `CLUSTER KEYSLOT`, `CLUSTER SLOTS`, `INFO`, `MULTI`, `EXEC`, `EVAL`, `GET`, `EXISTS`, `GETRANGE`, `STRLEN`, `SET`, `APPEND` and `DEL`. A successful conditional write uses [AWS's durable Multi-AZ acknowledgment](https://docs.aws.amazon.com/memorydb/latest/devguide/consistency.html). This path needs neither `CONFIG` nor `WAITAOF`.

On failover, redirection or a lost commit reply, stop the writer. Open the same cluster and namespace again, then call `repo.recover_writer(higher_term, kv, work)` with a newly authorized term. Resolve uncertain commits from recovered state before resubmission. During failover or resharding, retry opening with a bounded timeout. Never resume the old writer or restore an older MemoryDB snapshot under a live database. Doing so can lose acknowledged commits and undo fencing. The adapter never automatically replays writes.

The Docker gate runs the public constructor against an isolated TLS Redis Cluster. It checks recovery after a hard restart and a coordinated replica promotion during grouped writes. The writer fixture needs a Linux test executable compatible with Debian 13, Python 3 and Docker. It uses local AOF persistence and private test certificates. The live arm below passed three times on 2026-12-31, with one managed failover each on a small cluster. The writer could reopen after 17, 87 and 18 seconds, so expect write outages of more than a minute. Loss of an Availability Zone, sustained load and memory pressure remain untested. For a live smoke test of an existing cluster set `YESNO_TEST_MEMORYDB` to a dedicated test cluster URL and run `cargo test -p yesno-object --features redis --test redis memorydb_group_takeover -- --ignored --exact`. This writes a fresh test namespace and leaves its WAL keys in the cluster.

`YESNO_AWS_ONLY=object YESNO_AWS_EKS=0 AWS_REGION=... ./scripts/gate-aws.sh` runs the live arm. It creates billable resources, including a two-node MemoryDB cluster, an S3 bucket and an EC2 runner, and destroys them afterwards. It checks the direct writer and a reader on S3, including two minutes of concurrent commits, publications, checkpoints and sweeps, forces a MemoryDB failover during grouped writes, and verifies every acknowledged group after recovery.

## Group commit

On a Tokio runtime, start one worker per writer and clone its handle for concurrent callers. For example, given a repository, a work directory and an authorized term, the direct path can start with the following code.

```rust
use yesno_object::wal::{Change, GroupOptions};

let writer = repo.create_object_writer(term, 4, work).await?;
let group = writer.grouped(GroupOptions::default())?;
let (a, b) = tokio::join!(
    group.commit(vec![Change::Insert(1, 42)]),
    group.commit(vec![Change::Insert(2, 43)]),
);
a?;
b?;
group.flush().await?;
group.publish().await?;
let writer = group.shutdown().await?;
```

Use a caller error type accepting both the library error and its shared form in `Arc`. Direct `RemoteDb::commit` remains available for a single batch.

- Each nonempty submission stays intact. The worker combines admitted requests in FIFO order into one native transaction with one version. It sends replies in admission order after one conditional root update binds the offsets of every shard. Scheduling can still reorder when callers observe replies.
- Defaults are 5 ms from admission, 1 MiB of logical changes or 1,024 submissions, whichever comes first. The worker can drain already queued requests when busy. The delay excludes queueing for capacity and I/O. A large submission runs alone. The waiting queue holds up to 1,024 commands and has a 16 MiB logical byte budget. A single oversized submission reserves the whole budget. Caller-owned allocations, native encoding and active groups use additional memory.
- Dropping a future after admission discards its reply. `Closed` means the worker did not execute that command. An uncertain result can mean the entire group committed. Recover with a higher term and inspect state before retrying. There is no automatic request deduplication across restarts.
- `flush` returns the last durable version. Check each individual commit result. `snapshot`, `publish`, `checkpoint_wal` and `shutdown` also close the current group. Publication captures an acknowledged snapshot and uploads independently. Concurrent publish calls wait outside the queue for the previous upload. Shutdown waits for admitted publication and returns the writer. Stop new submissions first.
- Schedule reader publication separately. A direct writer can use `prepare_publication` to upload concurrently with commits. Run that future to completion. An interrupted HEAD update can require takeover.
- Schedule `checkpoint_wal` to bound replay. It uploads the 2 MiB slabs that changed since the previous recovery image, and verifies them before trimming. Through `GroupCommit`, commits continue during the upload and wait only for the local checkpoint at its start and the root update at its end. Requests made during one checkpoint share the next. `RemoteDb::checkpoint_wal` blocks its caller throughout. Punched and unused space is neither uploaded nor allocated on recovery. Unchanged slabs are checked for presence and length only, so changed bytes in an existing object go unnoticed until recovery. Direct and transactional modes also checkpoint before a new batch once references reach the larger of 1,024 and 16 times the shard count. `set_object_checkpoint_target` adjusts that local trigger. A group can exceed the target. The group worker starts that checkpoint in the background, and makes commits wait only at twice the target. A failed background attempt is retried by the next commit, and is reported to callers once the directory reaches that limit. KV mode supports early tail `offload`.
- After a checkpoint, `mark_wal` finds recovery images, direct segments, offloaded tails and retired single-key streams that no root can reference any more, along with abandoned uploads. Call `reclaim` on the returned plan to delete them. No waiting period is needed, commits can continue, and the plan stays valid after a takeover. Discard any pending plan before restoring an older KV root. A failed ownership check stops the writer, so recover as after a failed commit.
- Recovery uses the last committed cut. Old writer snapshots can remain stale. Missing HEAD over existing data requires operator repair. Never delete a prefix to bypass this check.

## Maintenance and limits

Writer startup checks duplicate creates and stale conditional overwrites on disposable probe keys. The underlying service must guarantee atomic conditional writes and strongly consistent reads. Writers also need listing and deletion for maintenance. Use separate read-only credentials on readers.

For shared checkpoints, `mark` lists unreachable objects and fences older publication attempts. Run the returned sweep's `reclaim` asynchronously. It waits two hours before deleting candidates. Remote payload access on a pinned view is limited to one hour. Refresh first for longer work. Retrying a sweep is safe. Restarting the process loses the pending plan, so mark again. Stop all writers and sweepers before manual restoration. Never apply an age-based bucket rule to live data.

A remote WAL writer records which chunks it changes, so a publication reads only those. It scans the whole database after a takeover, or when more than about a million chunks changed since the last publication. `Publisher::publish` with a local `Db` has no such record and always scans. Unchanged payloads are reused in every case.

The manifest is split into pages of up to 128 chunks. A publication uploads the pages it changed and a root that lists every page. Changes that are close together share pages, while scattered ones rewrite up to 12 KiB of metadata each. The root still grows with the database, by roughly 0.75 byte per chunk. Readers fetch the root and the new pages, and the writer and every view keep the whole manifest in memory. New pages of one publication share an object, which stays until none of them is in use. `compact` rewrites the pages as well as the payloads.

HEAD uses format 2. Checkpoints in format 1, from earlier development builds, are refused and must be published again under a new prefix. Single-key KV writers from those builds cannot be recovered either, because their streams used another layout.

Each WAL group rewrites the commit root, including the live object directory or stream offsets. Single-key KV streams also rewrite their own metadata and active tails. Schedule `mark_wal` to remove retired recovery objects. With a single-key KV it also removes the streams that earlier writers left behind, for which a custom adapter has to implement `Kv::delete`. FileKv keeps an empty lock file per removed key. A `create_writer` that fails before its first root can leave up to one small record per shard. Monitor space and KV transaction limits. Test with your provider and workload before relying on latency or durability.

Run `cargo test -p yesno-blob -p yesno-object --all-features` for the protocol and recovery tests.
