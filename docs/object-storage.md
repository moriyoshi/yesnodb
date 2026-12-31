# Object storage

The `yesno-object` library shares one yesnodb database with many readers through
an object store such as Amazon S3. One writer publishes snapshots, and readers in
other processes or on other hosts pick them up seconds later. Readers need only
read access to the bucket. They do not connect to the writer.

> **Experimental:** this is a Rust library, not a feature of the `yesnod` daemon.
> It has no daemon configuration, Flight endpoint, or language client. It is not
> published as a crate, and its stored formats can still change without a
> migration path. Do not make it the only copy of important data.

## When to use it

| Need | Use |
|---|---|
| Many read-only consumers that can be seconds behind, without running replicas | this library |
| Queries over the network, from any language | `yesnod` with [Arrow Flight](integrations.md#arrow-flight) |
| A standby that can take over from a running server | [replication](operations/replication.md) |
| Point-in-time recovery and retention | [backup and archiving](operations/backup.md), which also writes to object stores |

The archive and this library both write to object storage, but for different
purposes and in different formats. An archive cannot be opened by these readers,
and a published snapshot is not an archive.

## How it works

```mermaid
flowchart LR
    Writer["One writer<br/>local working copy"] -->|publish snapshot| Store["Object store"]
    Writer -.->|optional remote WAL| Log["WAL in objects,<br/>Redis or MemoryDB"]
    Store --> R1["Reader"]
    Store --> R2["Reader"]
    Store --> R3["Reader"]
```

A publication uploads the changed data as immutable objects, then switches a
small object called HEAD to the new version with a conditional write. Readers
see either the previous version or the new one, across all keys and shards, and
never a mixture.

There are two ways to run the writer:

- **Publish from a local database.** The database on the writer's own disk stays
  the authority. Object storage holds copies for the readers.
- **Keep the write-ahead log remote as well.** An acknowledged commit then
  survives the loss of the writer's host, and another host can take over. The
  local working copy is disposable.

## Publish and read

```rust
use std::{sync::Arc, time::Duration};
use object_store::{memory::InMemory, path::Path};
use yesno_object::Repository;

let repo = Repository::new(Arc::new(InMemory::new()), Path::from("sets"), "demo".into());
let db = yesno_core::Db::new();
db.insert(7, 42)?;

let mut writer = repo.publisher(1).await?;
writer.publish(&db.snapshot()?).await?;

let reader = repo.refreshing(Duration::from_secs(1)).await?;
let view = reader.snapshot().await?;
assert!(view.contains(7, 42).await?);
```

Replace the in-memory store with an S3 client for real use. Give each database
its own prefix and a stable, unique name, and keep both across restarts.

- **Publishing is scheduled by the application.** Publishing every two seconds
  with a one-second reader interval is a reasonable start for testing.
- **Keep one view for a whole query.** It stays on one version. Get a new view
  for the next query.
- **A view can read remote data for one hour.** Get a new one for longer work.
- **A reader cannot tell a quiet writer from a stopped one.** Monitor the writer
  separately.

## Terms and takeover

Each writer opens the database with a term, a number that must be higher than any
used before. Opening with a higher term fences the previous writer: its later
publications and commits fail. The library does not choose terms or elect a
writer. The application or its orchestration must do that, and must never start
two writers with the same term.

## Remote write-ahead log

| Log storage | What it needs | Notes |
|---|---|---|
| Objects | the object store only | The simplest option. Every commit waits for object writes. |
| Redis | a dedicated standalone primary, 7.2 or later | Commits are durable on that host's disk only. Losing the host and its disk loses recent commits. |
| Amazon MemoryDB | a single-Region cluster, version 7 or later | Commits survive the loss of a node. |
| Single-key store | any durable store with a conditional write | A baseline for adapters without transactions. |

Only the log uses Redis or MemoryDB. Readers and publications never do.

Commits submitted at the same time are grouped into one write. By default a group
closes after 5 milliseconds, 1 MiB of changes or 1,024 submissions.

An error from a commit means its outcome is unknown, not that it failed. Open the
database again with a higher term and check the recovered state before retrying.

### Redis settings

The writer refuses to start unless `appendonly` is `yes`, `appendfsync` is
`always`, `no-appendfsync-on-rewrite` is `no` and `maxmemory-policy` is
`noeviction`. Never let keys in its namespace expire.

- **Memory full:** Redis refuses the write, the writer stops, and no
  acknowledged commit is lost. A takeover also needs memory, so it fails until
  there is room again. Leave headroom above the size of the log.
- **Disk full:** Redis exits instead of acknowledging the write. Free some space,
  restart it, and open the database with a higher term.

## Routine maintenance

Nothing below runs by itself. The application has to schedule it.

| Task | Why |
|---|---|
| Publish | Readers see nothing newer until it runs. |
| Checkpoint the remote log | Recovery replays every commit since the last one, and the log grows until then. |
| Reclaim retired recovery data | Superseded checkpoints and log segments stay in the bucket, and with the single-key store, so do the records of earlier writers. |
| Reclaim old snapshots | Superseded snapshot objects stay in the bucket. Deletion waits two hours, so that current views keep working. |

Do not put an age-based expiry rule on the bucket. Old objects can still be part
of the current version.

## Measured behavior

These figures come from tests on 2026-12-31 in one AWS Region, with a small
database, one client host and up to two minutes of load. They show what to
expect in an evaluation, not a guarantee.

| Measurement | Result |
|---|---|
| Commit with the log in S3, median | 125 ms |
| The same while a checkpoint runs, median | 206 ms |
| Oldest unpublished commit to a verified read, median and maximum | 1.5 s and 2.4 s |
| MemoryDB writer reopening after a forced failover, three runs | 17, 18 and 87 s |

No acknowledged commit was lost in any of the three failovers. The 87-second case
has not been explained, so plan for write outages of more than a minute. Readers
keep serving published data during such an outage.

## Limitations

- There is one writer. Several writers cannot share a database.
- Failover is not automatic.
- The object store must honor conditional writes and return the latest data after
  a write. The writer tests conditional writes when it opens and refuses a store
  that ignores them.
- The writer and each view keep an index of the whole database in memory, and its
  top level is uploaded with every publication. Both grow with the database.
- Redis Cluster, automatic Redis promotion and MemoryDB Multi-Region are not
  supported.
- Restoring an older copy of the bucket or the log under a live database can lose
  acknowledged commits and undo fencing.
- Readers on many separate hosts, large databases, sustained load over hours and
  the loss of an Availability Zone have not been tested.

The library's own README, linked from the project README, covers the API, required
Redis permissions and every tuning option.
