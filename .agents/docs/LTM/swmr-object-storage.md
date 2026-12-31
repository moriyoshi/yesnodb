# Object storage for one writer and many readers

2026-12-31, baseline d157055. Local M0 experiment followed by experimental Rust libraries and S3 emulator trials. No deployed format or performance guarantee.

## Result

Initial M0 recommendation for native images was to preserve the allocator and logical addresses. Batch newly reachable or changed slots into immutable objects with an offset directory. Put the standalone extent trailers next to their payloads in the transfer format. Preserve logical trailer offsets when materializing. Test 64 KiB blocks as a simpler alternative. Whole slabs are expensive even for one change.

Median values over 12 incremental checkpoints per case. Data counts distinct physical payload slots including shared packed pages once. Index counts B-tree pages. Upload columns are modeled KiB per publication, uncompressed, excluding remote directories, protocols and WAL. Times measure only the local checkpoint call.

| Case | Data | Index | Changed slabs including headers / body only | 2 MiB slabs | 64 KiB blocks | Live delta | Local ms median / max |
|---|---:|---:|---:|---:|---:|---:|---:|
| Packed | 1 | 13 | 2 / 2 | 4136 | 232 | 65 | 33.8 / 62.2 |
| One bitmap | 1 | 5 | 3 / 2 | 6184 | 360 | 69.01 | 36.0 / 55.7 |
| Scattered | 32 | 24 | 14 / 8 | 28712 | 1896 | 411.75 | 93.5 / 99.3 |
| Bulk | 128 | 38 | 17 / 8 | 34856 | 2824 | 1211 | 92.7 / 111.6 |

In the scattered case whole slabs cost about 70 times the live delta. At one publication every two seconds that implies 14.0 MiB/s versus 0.20 MiB/s averaged over the interval at median sizes. Time spent before upload reduces the usable transfer window. Local calls all fit within two seconds on this host. These experiments do not establish sustained remote freshness.

## Construction and checks

Scratch crate under .agents-workspace/tmp/swmr-m0 with a path dependency on yesno-core, cargo 1.100.1, offline release build, local Linux filesystem. Run cargo run --offline --release from there. The instrument is disposable. Reconstruct as follows.

1. Open fresh Db with four shards and defaults otherwise. Seed one batch per key. Packed uses keys 0 through 1023, others 0 through 127. Each key has 16 prefixes p from 0 through 15. Insert p * 65536 + 5 * i for i starting at zero, 40 values per prefix for packed and 5000 otherwise.
2. Checkpoint and prune. For rounds r from 1 through 12 insert r * 65536 + 40000 + r into each of N keys j * key_count / N for j from zero through N minus one, in one batch. N is 1, 1, 32 or 128 in table order. Time Db::checkpoint with Instant, then prune. No pacing or concurrent writes. Exclude seed from medians. One run per case.
3. For each shard use store::superblock::pick and n_slabs. Compare exact bytes with the preceding image, counting new units in full. Omit reserved slab zero and charge its two superblocks per shard plus the 8192-byte MANIFEST for 40 KiB total. Compare slab bodies separately after the first 8192 bytes. For blocks split each nonreserved slab into 32 aligned blocks.
4. Walk the selected B-tree via index/node.rs and index/tree.rs layout, page ID times 64. Deduplicate by shard and address. Charge node_size for pages, class_size for payload slots via fsck::slot_base and the class in slab metadata. Charge each newly live address or changed byte range once. Independently compare standalone eight-byte trailers via alloc::trailer_offset and fsck::slot_index. Add changed or new 8192-byte headers including superblocks and a full MANIFEST. This is a read-only reachable image cost. Full scans and byte comparison are research instruments. A production publisher should capture changes during checkpoint including relocations and metadata.
5. Apply those live ranges at original offsets to a separate sparse directory, preserving apparent file lengths, copying MANIFEST and leaving WAL behind. Close the previous reader before updating this scratch mirror. At seed and every round reopen via Db::open_reader. For every key and prefix assert last seed member present and low value 1 absent. Test all 12 rounds of additions against the current cut including future absences. All 52 images passed. Omitting trailers failed the very first bitmap image at key 0 prefix 0 while the source returned true. These probes cover selected membership, not exhaustive equality, crash recovery, writable restoration or concurrent publication.

## Read and mapping costs

With warm index and trailer metadata, model one cold fetch per distinct payload unit touched by a full key scan, no coalescing across units. Mean over keys after round 12 for 2 MiB / 64 KiB units was 1.00 / 1.02 packed, 1.05 / 3.02 one bitmap, 1.29 / 5.36 scattered and 3.17 / 14.41 bulk. These are logical counts. Remote latency and cache hit rates need measurement. A packed delta can fragment reads across generations. Measure that cost before choosing compaction thresholds.

For an assumed 32-byte location entry per unit, 1 TiB of dense address space needs 16 MiB at slab granularity or 512 MiB at 64 KiB. Bulk finished with 20 nonreserved slabs, hence 640 B or 20 KiB respectively. A flat slot directory for its 2048 payloads and 40 index nodes at seed would cost 65.25 KiB. Prefer a paged copy-on-write directory with a small root. These estimates exclude object names, page overhead and checksums outside the entry.

## Implemented storage boundary

The default yesno-object library takes a pinned Db snapshot. It packs native logical chunks into immutable segments up to 4 MiB. The logical view avoids racing mutating shard files, makes lazy reads possible and separates publication from the native recovery layout. A publication uploads only changed payloads and [changed manifest pages](#incremental-publication). A logical digest permits equivalent repacking at the same version. Compaction can recreate the payloads from a trusted snapshot.

The design draws on [LanceDB reader refresh](https://github.com/lancedb/lancedb/blob/main/rust/lancedb/src/table/dataset.rs) and [Lance manifest discovery](https://github.com/lancedb/lance/blob/main/rust/lance-table/src/io/commit.rs). Readers discover immutable manifests via GET of one HEAD. The writer probes create and stale overwrite preconditions before claiming a higher externally authorized term. It writes segments, manifest pages and the root in any order, waits for all of them, then conditionally advances HEAD. Ambiguous writes require readback. An abandoned probe is harmless. Missing HEAD over existing database data requires repair.

A reader pins one generation and validates payloads as fetched. Refresh on demand coalesces work and can start before expiry. After expiry a failed check returns an error. A successful check cannot establish writer progress. The default 16 MiB cache shares concurrent segment downloads. Budgets below 4 MiB use range reads. Snapshot garbage collection inventories candidates and fences stale publishers via HEAD. The two-hour grace period covers the one-hour limit on remote access through an old pin. This collector only covers the shared snapshot namespace.

## Independent append-only blobs

Only the optional WAL path needs KV. The yesno-blob library has a dev-only dependency on yesno-core for scanner tests. Each stream uses one checksummed JSON value with absolute offsets, epoch, receipts, segment directory and bounded raw tail. A compare-and-swap commits an append. Offload publishes a freshly named immutable segment before advancing the directory. Sealing and forking preserve committed prefixes. Logical trim leaves objects intact. Metadata and JSON expansion count against provider limits.

FileKv uses local locking and synced replacement. ObjectKv uses conditional writes in a separate prefix with a nonce to resolve lost replies. Host-local storage cannot protect the tail against host loss. An early Winterbaume smoke run with FileKv started at offset 90 with capacity 32, appended abc three times under distinct IDs and offloaded after each of the first two. Reopening and reading the half-open range 91 to 98 returned bcabcab across a repeated object and the tail. Segments were content-addressed at that time.

RemoteDb applies each batch to a private local database and appends exact native WAL bytes per shard. One fenced KV root binds the committed ends across shards before acknowledgment. After an unknown outcome recover before deciding whether to retry. Takeover fences publication, claims the WAL root, seals and forks streams at that cut, and replays into a fresh directory. Opening the native database itself appends epoch fences. Account for those bytes before subsequent commits.

A checkpoint_wal uploads verified native images with replay offsets, limited to [changed slabs and without holes](#recovery-image-reuse-and-holes). The root must point at the new base before any shard trim. Shared publication is independent of recovery checkpoints. Repeated checkpoints accumulate retired slabs until [mark_wal](#reclaiming-recovery-objects) runs. Single-key KV streams are [covered too](#retired-single-key-streams).

## End-to-end freshness experiment

One release run on one host against a disposable Docker Winterbaume S3 endpoint over loopback. Use object_store AmazonS3Builder, Repository prefix db, ObjectKv prefix kv and four local shards in a fresh directory. Seed keys 0 through 255 with Change::Store in one batch using the 16 prefixes and 5000 values per prefix above. Checkpoint the WAL and publish. The initial 32 MiB occupied eight segments.

Schedule 200 batches at 125 ms intervals from a fixed start. Await each commit in sequence. Batch j inserts j into all keys 300 through 307. Before batches 50, 100, 150 and 200 take a blocking WAL checkpoint. Launch publication of a captured snapshot when completion crosses the next two-second tick and finish with a final tick. There were 13 timed publications. Two independent readers in the same process check every 50 ms with a one-second refresh interval and a 25 percent early window. Each has a separate client and 16 MiB cache. At each new version verify all eight marker sets against 1 through the version minus the seed version and compare key 1 to its full seed set. Charge each newly observed batch through completion of verification. Use nearest-rank p99, the 198th sorted sample.

| Reader | Acknowledgment to verification p50 / p99 / max ms | Scheduled arrival to verification p99 / max ms |
|---|---:|---:|
| 0 | 1602 / 2890 / 3069 | 2919 / 3102 |
| 1 | 1546 / 2804 / 2900 | 2829 / 2930 |

Each reader made 14 payload GETs and retained 4,217,664 bytes. Scheduled arrival to commit took 19 / 746 / 909 ms at p50 / p99 / max. Checkpoints took 864, 407, 485 and 451 ms in order. Afterward offload, delete key 300, add 201 to key 308, drop the writer and recover at term 2. Add 202 to key 309 and compact. All 256 seed keys, the seven remaining marker sets, deletion and new memberships verified. This short local run gives no latency guarantee for remote S3, separate hosts, sustained load or network faults.

## Writer process loss

Run a release parent and disposable writer child against the same emulator setup. Seed and publish 64 keys with ordinal 1 across four shards. Recover the child at successive even terms and pause its ObjectKv wrapper immediately before or after a successful compare-and-swap. After two takeover root updates the third root update commits a batch and the fourth can activate a recovery base. Send SIGKILL once per case.

1. Term 2 paused before committing marker 2.
2. Term 4 paused after committing marker 4 and before client acknowledgment.
3. Terms 6 and 8 paused before and after first base activation respectively.
4. Term 10 paused before replacement base activation.
5. Term 12 paused after trimming the first shard of the replacement.

In each of six cases the existing reader continued to see the prior publication. Recover at the next odd term, compare all 64 sets, commit that odd marker, publish and verify through the reader. Final values were 1, 3, 4, 5, 7, 9, 11 and 13. Marker 4 demonstrates the ambiguous acknowledgment window. The parent and storage service stayed alive. This exercise covers process loss at operation boundaries. Host loss and kills during a provider request remain untested.

## Group commit and direct object WAL

Group requests before generating native WAL. A single batch can span shards. Only the root authorizes acknowledgment across them. FIFO order matters for mutations to the same key. Members share one version. The worker owns the private writer, so cancelling a waiter cannot cancel its admitted commit. A separate publication permit keeps subsequent publish calls outside the queue until the first HEAD update finishes.

Direct mode writes UUID-named immutable objects per changed shard in chunks of at most 4 MiB. A conditional object root includes their checksummed directories. Only this root uses the ObjectKv envelope. Recovery reads up to eight segments concurrently per active shard in order. Its cost grows with live object count. The root also grows until the next native checkpoint. Both modes bind new WAL roots to HEAD by backend and unique identity. Legacy KV roots retain their original encoding.

The [Lance MemWAL specification](https://lance.org/format/table/mem_wal/) warns that deleting an old position can defeat collision-based fencing. Our stale uploads cannot change the committed cut after takeover. Collection is safe here because names are never reused and only the claimed root is read, see [below](#reclaiming-recovery-objects). Lance also rejects a table version restore involving MemWAL, because versions and shard state can move independently. Our publication HEAD and recovery root have different purposes too. Reverting a shared checkpoint cannot roll back acknowledged writes. [LanceDB distributed writes](https://docs.lancedb.com/enterprise/v1-17-0/enterprise/distributed-real-time-write) use independent streams owned by one table node. The per-shard format alone gives no common commit marker. A single conditional root adds that marker at the cost of a serial update and waiting for the slowest participating shard.

### Grouping experiment

One local release run with a fresh Winterbaume bucket over loopback as above. Four Tokio threads, four shards and a distinct database per row. For each key 0 through 15 run one concurrent task. Each task awaits 16 inserts of ordinals 0 through 15 one at a time. Use default GroupOptions and vary only max_requests. Measure wall time from task launch to last completion. Sort the 256 per-call durations and take samples 128 and 254 for p50 and p99. Read the last version via flush, shut down cleanly and recover in term 2. Check all 256 memberships. No checkpoint during the run.

| WAL | Request limit | Groups | Elapsed ms | p50 / p99 ms | Recovery ms |
|---|---:|---:|---:|---:|---:|
| Direct | 1 | 256 | 2877 | 167 / 467 | 144 |
| Direct | 1024 | 16 | 428 | 26 / 36 | 164 |
| ObjectKv tail | 1 | 256 | 9028 | 547 / 808 | 742 |
| ObjectKv tail | 1024 | 16 | 814 | 55 / 80 | 305 |

Tiny inserts and one local emulator make this a batching experiment. It does not predict a dedicated KV service, sustained operation, checkpoint costs or real S3 latency. Separate in-process tests interrupt both paths around the root update. The earlier SIGKILL runs predate grouping.

## Transactional KV tails and Redis

The original Blob uses single-key CAS. KvLog stages generic mutations against the writer's root. A new database chooses the latter if its Kv advertises transactions. Recovery checks the stored identity and probes the actual transaction method before claiming HEAD. In transactional mode the root binds the writer term and owner, all shard directories, absolute offsets and tail checksums. It is the only published version of the mutable tails. A takeover first wins the root, then loads tails. A subsequent takeover can interrupt that read and the final CAS fences the stale writer.

A group checks the exact old root and the lengths or absence of touched tail keys, appends raw bytes and updates the root in one operation. The caller must await sync on the returned receipt. A failed sync cannot be resolved through a readback. New bytes enter Redis only when the resulting shard tail stays below 256 KiB. Otherwise stage verified immutable objects and delete the previous tail with the root update. Object chunks are bounded to 4 MiB but a large batch is still buffered locally. Root serialization and rehashing the local tail remain costs. A checkpoint updates the base and retires covered tail data in one transaction.

The original RedisKv implementation preflights Lua mutations and pipelines the script and WAITAOF on one socket without reconnect. The native command path below is now the default. See [Redis WAITAOF](https://redis.io/docs/latest/commands/waitaof/) for the connection scope, timeout result and blocking restrictions. Local AOF synchronization and one durable primary are the operating assumptions. Independent failover fencing and rollback of the KV service are outside this design.

### Redis comparison with Lua writes

Repeat the grouping experiment above five times using a fresh disposable local Redis 7.4.12 primary with AOF always and Winterbaume over loopback in each run. Keep the original 16 concurrent submitters, four shards, 256 single inserts and full membership verification. Use a fresh connection per Redis row shared by that writer and its recovery, with no explicit offload. The small workload fits the active tails. Run direct then Redis in each trial, request limit 1 then 1024. Exclude a trial overlapping a deliberate mutation build and use a fresh replacement. Each column below is the median of five per-run statistics.

| Backend | Request limit | Groups | Elapsed ms | p50 / p99 ms | Recovery ms |
|---|---:|---:|---:|---:|---:|
| Direct | 1 | 256 | 2467 | 153.0 / 208.9 | 167 |
| Direct | 1024 | 16 | 338 | 21.0 / 25.2 | 108 |
| Redis with Lua | 1 | 256 | 1632 | 98.7 / 132.1 | 76 |
| Redis with Lua | 1024 | 16 | 261 | 16.1 / 19.0 | 75 |

The grouped elapsed ranges were 282 to 397 ms for direct objects and 245 to 266 ms for Redis. Fixed ordering, host load and a tiny workload limit interpretation. This does not measure cloud latency, checkpoint stalls or sustained offload. The dedicated Redis gate kills the server during a sequence of commits, retains the AOF volume, restarts the server and opens a fresh writer against an empty object store. Each acknowledged marker must be present across every key, and at most one uncertain marker may be present in full. This tests process loss with the host page cache intact.

### Native Redis commands and optional Lua

RedisKv::connect now watches the union of condition and mutation keys before testing existence, equality and length. Watch even a blind append because the destination can change type or grow between preflight and execution. Open MULTI at the end of the first pipeline and check that it succeeded before sending any mutation. Otherwise a denied MULTI could turn the following commands into independent writes. DISCARD closes a failed predicate. A nil EXEC signals a definite conflict and no mutation. Require queued responses, one successful EXEC result per mutation and local WAITAOF confirmation. WAITAOF runs outside MULTI. Taking the only socket out of its mutex slot while a transaction is in progress prevents cancellation from exposing an open transaction to another caller. The adapter never reconnects itself.

RedisKv::connect_with_lua keeps the script as an explicit optimization. Both modes use the same keys, binary values and recovery protocol. Tests deny the scripting command category before connecting in native mode and after restarting Redis. They also interrupt the client between the pipelines, modify a predicate key or an append target and exercise takeover in both directions.

Repeat the earlier 256-insert test on one local Redis 7.4.12 primary with AOF always and one Winterbaume instance. Run six paired rounds with native first on even rounds starting at zero, Lua first on odd rounds, and request limits 1 then 1024 within each mode. Use fresh database names, a new connection for each case and the same connection for its clean recovery. Exclude startup and recovery from elapsed time. All 24 cases verified every membership after recovery.

| Request limit | Groups | Native elapsed median ms | Lua elapsed median ms |
|---|---:|---:|---:|
| 1 | 256 | 1692 | 1549 |
| 1024 | 16 | 266 | 275 |

With grouping each mode finished first three times. Without grouping Lua finished first five times. This loopback measurement cannot establish the cost of another network round trip in a deployed service.

### Full memory and full disk

Checked on 2026-12-31 against the pinned Redis 7.4.12, first by hand and then in the gate for native and Lua writes.

- **Memory.** The concern was a script or transaction that deletes a tail, which Redis allows when full, and then fails to replace the root that refers to it. Redis prevents both. MULTI refuses the SET when it is queued and EXEC discards everything. A script is judged at its first write: if that is a SET it fails with nothing applied, and after a DEL the remaining writes are allowed. A Lua offload can thus succeed at the limit while a native one fails. The fixture sets `maxmemory` to one byte, requires the commit to fail, requires a takeover to fail, removes the limit and compares all 64 keys.
- **Disk.** With appendfsync always, Redis exits with status 1 when it cannot write its log, before it replies. The gate runs it on a 64 MiB tmpfs volume, fills that during grouped writes, frees the space and restarts. A second container keeps the volume mounted meanwhile.

MemoryDB uses the Lua path, but its own behavior at the memory limit has not been tested.

### Single-Region Amazon MemoryDB

RedisKv::connect_memorydb selects a distinct durability contract. The successful script acknowledgment is durable under [single-Region AWS consistency](https://docs.aws.amazon.com/memorydb/latest/devguide/consistency.html). Single-Region membership remains an operator assertion. A verified MemoryDB hostname alone cannot establish it. A separate key prefix contains a SHA-256 hash tag of the exact namespace bytes. The namespace stays on one slot across all logical WAL shards, including during probes. Discover its primary at each open, [asking other nodes](#reopening-after-a-failover) if the claimed one fails its probe, and check role and noeviction on that socket. Preserve the existing uncertain-commit rule on any failed script or lost reply. Reopen for fresh topology and fence the old writer with a higher term before continuing.

The protocol fixture in scripts/gate-redis.sh uses a local, single-node TLS Redis Cluster with CONFIG and WAITAOF denied. It exercises the adapter below the AWS hostname check. The full writer fixture runs the public constructor against a second isolated TLS cluster. A private hosts file and certificate identify separate seed and node names. Only the named test user can discover slots and run EVAL. The local server uses AOF always. A hard restart exercises process loss. Coordinated promotion tests topology changes with the old seed pointing to the demoted node. The client must rediscover the primary on open.

The first process commits a group, checkpoints, commits another value and offloads it. Subsequent groups each contain two submissions spanning 64 keys. Export all independent object data after connection loss. The next process checks that recovery fails without a known committed segment, restores it and reopens at a higher term. Every acknowledged group must survive and the sole uncertain group must be entirely present or absent. Check fencing, another checkpoint and replay, then compare the published reader with the expected contents of all 128 keys. Qualify failures during writes on AWS before production, with the [live arm](#live-aws-arm). See the [operator notes](../../../yesno-object/README.md#amazon-memorydb-durability).


### Reclaiming recovery objects

RemoteDb::mark_wal covers wal-base-v1, wal-direct-v1, wal-tail-v1 and wal-segment-v1. It lists candidates, removes everything the current root references, then conditionally rewrites the identical root to prove ownership. The order carries the safety argument. Only the owner of the root can make an object live, and names are fresh UUIDs. An object listed before the ownership check was therefore uploaded by this writer or an earlier one, and is either in the current root or dead forever. A successor uploads only after its own claim, which must come after the check. Checking first and listing second would name the successor's live objects.

No grace period is needed, unlike the shared snapshot sweep. Published readers never open these objects. A recovery reads only the root it has claimed, and a recovery superseded during that read would fail its final conditional update anyway. The grouped form lists outside the FIFO, because uploads that finish later are either in the root at the check or were never listed.

Three deliberate faults were each caught by the tests: reversing the two steps, skipping the ownership check, and omitting a base object from the live set. Only a takeover paused exactly after the check catches the first. The per-mode tests also delete every kept object in turn and require recovery to fail, so the live set is not larger than needed.

#### Retired single-key streams

Each takeover seals one KV record per shard and forks it, so the old records used to stay forever. Their segments were named by content under a bucket-wide `wal/v1`, which let forks and unrelated databases share one object. No local reasoning could then prove a segment dead. Since 2026-12-31 a segment has a UUID name under `wal-segment-v1` in the database prefix, and only forks share it.

- **Finding the records.** Kv cannot list. The root therefore names every stream that may have a record. A takeover adds the names of its forks in the update that claims the root, before it creates any, so a takeover that dies halfway leaves nothing unlisted. A later pass drops a name once its record is gone. Creation is the exception: there is no root yet, so a failure can leave one small record per shard.
- **Late offloads.** A segment becomes live through the record of its stream, not through the root. An offload whose reply was lost could still take effect after the listing and revive a marked segment. The pass first rewrites each live record through `Writer::settle`, which changes a revision counter, so an earlier conditional update no longer matches.
- **Takeover.** The root update that follows proves that no successor had forked the streams. A successor forks the sealed state, so it can share only segments that the plan spared.

Four planted bugs were each caught: settling without the write, not announcing the forks, not sparing live segments, and naming live streams. FileKv keeps an empty lock file per deleted key, because another process may be waiting on it.

### Recovery image reuse and holes

An image stores each 2 MiB slab up to its last nonzero byte, and nothing for a slab of zeros. The engine punches only slab bodies, so a punched slab costs its 8 KiB header. Restoration sets the file length and writes only stored bytes, so holes stay unallocated. Free slabs that the engine has not punched yet are still uploaded.

A slab whose digest matches the previous image keeps that object, after a HEAD request confirms its presence and length. A missing or truncated object is uploaded again. Changed bytes of equal length are not detected before recovery. An unreadable previous directory leads to a full upload.

Reuse keeps the [collection argument](#reclaiming-recovery-objects) intact because only the image in the installed root lends objects. A candidate is absent from the root that was current at the ownership check, so no later image can inherit it.

Measure with `create_object_writer`, four shards and an in-memory store adding 20 ms per request. Store 32,000 keys with four chunks of 400 values each. Take a WAL checkpoint after each step. The 1 and 512 changes insert one value into evenly spread keys. The deletion removes keys 3,200 and up, followed by five checkpoints with one insertion between them. Release build, one host, one run per version. A second run of the old version agreed within about 6 percent.

| Checkpoint | Uploaded KiB before / after | ms before / after |
|---|---:|---:|
| First | 114,780 / 105,176 | 1,238 / 1,133 |
| Nothing changed | 114,762 / 42 | 966 / 421 |
| 1 key changed | 114,762 / 3,653 | 1,000 / 553 |
| 512 keys changed | 114,762 / 8,025 | 1,053 / 580 |
| Third after deletion | 114,762 / 8,028 | 1,033 / 474 |
| Fourth after deletion | 114,762 / 16,217 | 968 / 442 |
| Fifth after deletion | 114,762 / 4,449 | 967 / 388 |

Recovery after the deletion downloaded 24,445 KiB instead of 114,798, took 940 ms instead of 2,169, and allocated 24,544 KiB instead of 114,720. Part of the time saved comes from moving four slabs per shard at once, which the old code did not do. One changed key still costs a few MiB, because its slab moves whole. Every checkpoint still reads and hashes the whole local file and sends one HEAD request per unchanged slab.

### Checkpoints beside commits

The group worker takes a recovery image in three steps. It writes a native checkpoint and freezes the shard files with the engine's backup lease. A separate task uploads the slabs. A short exclusive step then installs the image under the commits made in the meantime, and trims each log to the replay position of the image, which now lies inside the log. RemoteDb::checkpoint_wal runs the same steps in sequence.

- The engine checkpoints inside a commit when its own policy fires, and would block that thread on the lease. The capture can need the same runtime thread, so this would be a deadlock. Both opens therefore turn the engine's policy off, and `RemoteDb::enforce_policy` applies the default thresholds before each batch. While a capture runs, it skips a due checkpoint and waits only at the hard memory limit. No test covers a missed opt-out at one of the two opens, because the default thresholds are 60 seconds or 256 MiB.
- An upload in progress is not in the root, so mark_wal would have classed it as dead. The capture records each name before its upload, and the sweep spares those names. This is the one exception to the [collection argument](#reclaiming-recovery-objects).
- A checkpoint requested during a capture waits for a newer one, because the running image can predate commits before the request. All such requests share one image.
- Shutdown and dropped handles finish a running capture. A failed commit aborts it.

Measure with the corpus and store of the [reuse measurement](#recovery-image-reuse-and-holes). One submitter commits single insertions in a closed loop through GroupCommit during a checkpoint, with 20 more commits between rounds. Release build, one host, one run per version.

| Checkpoint | Longest commit ms before / after | Commits during it before / after |
|---|---:|---:|
| None | 74 / 74 | 14 / 14 |
| First, whole database | 1,261 / 572 | 2 / 9 |
| Three later ones | 729 to 802 / 194 to 215 | 2 / 7 to 8 |

The checkpoint itself takes as long as before. What remains of the stall is the native checkpoint, one log upload and two root updates, and it grows with the changes since the last checkpoint. Hashing still runs on the Tokio runtime.

### Incremental publication

`changes.rs` records the last version that changed each chunk or whole key. RemoteDb records a batch right after its native commit and before any snapshot can contain it. A publication reads entries newer than the published version. Entries newer than its own snapshot are harmless, because they are read at the older version and stay recorded. Entries are dropped only after HEAD moves, so a failed publication loses nothing. The record starts at the recovered version after a takeover and restarts when it exceeds 2^20 entries. If it does not reach back to the published version, the publication scans everything.

`manifest.rs` keeps 96-byte entries in pages of at most 128, ordered by key and prefix, under a root of 72-byte references. HEAD carries the wrapping sum of a 128-bit checksum per entry over its position, cardinality and values. The sum can be updated page by page. It detects defects, not a hostile writer. It does not cover the payload checksum or location, which the page digest covers.

Measure with `create_object_writer`, four shards and an in-memory object store that adds 20 ms to each request. Seed 1,000, 8,000 and 32,000 keys with four chunks of 40 values each and publish. Then for 1, 32 and 512 keys spread evenly, insert one value into chunk 0 of each, commit, publish and refresh one reader. Repeat seven times, take the median time, and count bytes and requests in the last round. Release build, one host.

| Chunks | Changed | Publish KiB before / after | Publish ms before / after | Refresh KiB before / after | Refresh ms before / after |
|---:|---:|---:|---:|---:|---:|
| 4,000 | 1 | 718 / 12 | 95 / 43 | 718 / 12 | 45 / 64 |
| 4,000 | 512 | 762 / 423 | 101 / 47 | 717 / 378 | 47 / 66 |
| 32,000 | 1 | 5,775 / 33 | 165 / 44 | 5,775 / 33 | 66 / 64 |
| 32,000 | 512 | 5,809 / 3,065 | 164 / 57 | 5,768 / 3,024 | 65 / 71 |
| 128,000 | 1 | 23,136 / 103 | 418 / 44 | 23,136 / 103 | 145 / 65 |
| 128,000 | 512 | 23,171 / 4,743 | 420 / 66 | 23,130 / 4,702 | 146 / 81 |

Publication takes two round trips instead of four, because uploads run together. A refresh takes three instead of two, since pages come after the root, so **it is slower than before on a small database**. The added latency is per request and ignores bandwidth, which understates the gain on a real network. Evenly spread keys are close to the worst case for page reuse.

Two earlier layouts were measured and dropped. JSON pages of 256 entries with one object each needed 515 PUTs and 829 ms for 512 changes in 128,000 chunks. Packing the pages of a publication into one object fixed the request count, and binary entries cut the bytes. A wrapper store that does not forward `get_ranges` through its own counters hides these reads, which made one intermediate run look better than it was.

The root still grows with the database, at 72 bytes per page. Page objects can hold mostly dead pages until `compact`, and nothing schedules that. Encoding runs on the Tokio runtime, with a yield every 64 chunks. A local `Db` publisher has no change record and scans every time.

### Live AWS arm

The object arm of scripts/gate-aws.sh provisions a single-Region, one-shard MemoryDB cluster with one replica in a second zone, and an S3 bucket. The runner image carries the crate's own ignored fixtures. The host requests FailoverShard once 100 groups are acknowledged, requires the writer to end with an unknown outcome, recovers with a bounded reopen, and requires MemoryDB's event log to report a completed failover. AWS allows five such calls in 24 hours.

The cluster uses open-access behind a security group that admits only the runner, so no password passes through Terraform state or Systems Manager. The local gate covers authentication and restricted commands.

The exact runner script was rehearsed against a local TLS Redis Cluster and Winterbaume, with a stub for the two AWS CLI calls. The rehearsal says nothing about AWS timing or durability.

One live run passed on 2026-12-31 in ap-northeast-1, with two db.t4g.small nodes on engine 7.1 and a t4g.large runner. All 41 resources were destroyed afterwards.

| Observation | Value |
|---|---:|
| Groups acknowledged when the failover was requested | 112 |
| Groups acknowledged when the writer was interrupted, about 4 s later | 270 |
| Groups recovered | 270 |
| Wait for the first successful reopen | 17.0 s |
| Failover request to full verification | 26 s |
| Direct S3 commit, median / max of 20 | 120 / 212 ms |
| S3 acknowledgment to visible in a refreshing reader, median / max of 20 | 639 / 686 ms |

The interrupted group had not landed, so this run did not exercise an uncertain group that survived. The S3 figures come from one writer and one reader in the same process, with a publication after every commit of 64 inserts and a one-second refresh interval. They are not a load test. One failover shows that the protocol works on the service, not how often or how long failovers take.

#### Second run with sustained load

A second run passed the same day on the same instance and node types, after publication became incremental and recovery images gained reuse and background upload. It added `s3_sustained_writer`. That fixture seeds 8,000 keys with four chunks of 400 values each, then for 120 seconds runs four loops on one Tokio thread: one submitter committing 17 inserts at a time in a closed loop, a publication every second, a WAL checkpoint with a concurrent sweep every four seconds after the last ended, and a reader with its own S3 client and cache and a one-second refresh interval. Afterwards a successor recovers without a shutdown from what the sweeps kept. The fixture checks every marker, the cardinality of every key and a published sample.

| Observation, direct mode on S3 | n | p50 ms | p99 ms | max ms |
|---|---:|---:|---:|---:|
| Commit without a checkpoint | 770 | 122 | 174 | 344 |
| Commit beside a checkpoint | 84 | 210 | 699 | 699 |
| Publication | 120 | 190 | 600 | 722 |
| Checkpoint | 21 | 879 | 1,316 | 1,316 |
| Oldest newly visible commit to verified read | 118 | 1,459 | 1,999 | 2,207 |

A publication averaged 1.0 MB, against 28.7 MB for the seed, and read at most 152 of about 32,000 chunks. The sweeps removed 3,526 objects. Recovery took 1.8 s. With few checkpoints, the p99 columns of the smaller samples are their maxima.

The failover was requested after 126 groups and interrupted the writer about 3 s later. All 259 acknowledged groups were recovered. **The first successful reopen took 87.0 s, against 17.0 s in the first run**, and full verification finished 94 s after the request. Two samples only bound this from below. Plan for a writer outage of more than a minute. Readers do not use MemoryDB. See [below](#reopening-after-a-failover) for what is known about the delay. Again no uncertain group survived. All 41 resources were destroyed, and separate queries found nothing billable left.

Not covered: readers on separate hosts, a failover during a checkpoint, concurrent submitters, and databases beyond about 26 MB.

#### Reopening after a failover

MemoryDB's event log, read after each run, splits the reopening times. All values are seconds after the FailoverShard request, and the reopening value is estimated from the moment the writer was interrupted plus the wait that the fixture printed.

| Run | Failover reported complete | Writer reopened |
|---|---:|---:|
| First | 22 | about 21 |
| Second | 43 | about 91 |
| Third, with the fix below | 29 | about 19 |

The service was slower in the second run, but about 48 s came after it reported completion. **The cause is not proven**, because the fixture discarded every error. The adapter had a defect that fits: it asked whichever node the cluster endpoint reached first for the slot owner and tried only that owner. An old primary that still answers and names itself makes every retry repeat the same failure.

Opening now also asks the other nodes in that reply, and probes each distinct primary they name. The probe is a real durable write, so a node that merely claims the role cannot pass. Replies during opening are limited to 3 s instead of 10 s, since one attempt could previously spend most of a minute on successive steps. Discovery asks at most 16 further nodes, and every address must pass the same endpoint check as the seed. The error lists each failed step with its node.

Scripted nodes reproduce the stale answer, both with writes that hang and with writes refused as CLUSTERDOWN. Without the extra nodes that test fails. This shows that the defect existed and is gone, not that it caused the 48 s. The live fixture now prints the endpoint's addresses and the error whenever either changes.

The third run, `yn-object-1231r3`, passed on 2026-12-31 with this code and recovered all 214 acknowledged groups, but **did not reproduce the slow case**, so the cause of the 87 s stays unproven. Its trace shows a different pattern from the suspected one:

- The cluster endpoint kept both addresses throughout, and discovery always answered. DNS changes played no part in this run.
- Every reported failure was the old primary, named as the owner but unreachable. It refused connections until about 7 s, then connection attempts timed out after 5 s each. No node was seen that still answered as a stale primary.
- The successful try, the 27th, took about 5 s. That fits one more timeout on the old primary followed by asking the other node, but the trace does not record steps within a successful try.
- The writer opened about 10 s before AWS reported completion, so that event is not the moment a primary becomes usable.

An unreachable old primary thus cost up to 5 s per try, the connection limit. It would not account for 48 s by itself unless the topology also stayed stale. **Since that run, one try probes every named primary and asks every other node at the same time**, and the first successful write probe wins. Scripted nodes reproduce an unreachable primary that a surviving node still names. Opening past it takes well under a second, and handling the same steps one after another fails that test. A try in which no node is usable can still take several seconds. Each open now also contacts the replica. This version has not run on AWS.

The sustained S3 fixture gave similar figures to the second run: a commit p50 of 125 ms, 206 ms beside a checkpoint, and an oldest commit to verified read of 1,476 ms at p50 and 2,426 ms at most over 119 observations. All 41 resources were destroyed, and separate queries found nothing billable left.
