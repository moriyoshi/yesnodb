# yesno Development Journal

Append-only working log. New entries go at the **end** of the file, under a `## YYYY-MM-DD — <short title>` heading. Do not edit or delete existing sections; the `reconcile-journal-ltm` skill is the only sanctioned remover, and only for entries already consolidated into `.agents/docs/LTM/`.

What belongs here:

- design decisions and the alternatives you rejected, with the reason
- bug classes found, and which test layer did or did not catch them
- benchmark results, before and after
- peer code review findings and their resolution
- anything a future agent would otherwise have to rediscover

What does not belong here: routine "ran the gate, it passed" notes, and open follow-ups ( those go to `.agents/docs/TODO.md` ).

Entries accumulate until `good-sleep` distills them into topic documents under `.agents/docs/LTM/`, at which point a `## LTM Consolidation Record` section records the mapping.
---

## LTM Consolidation Record

**Audited entry by entry on 2026-10-12**, against the long-term memory documents rather than
against the previous record. Every substantive entry this file carried has been verified present
in `.agents/docs/LTM/` -- by probing distinctive facts in the target document, not by trusting a
mapping row -- and has been removed. What remains is this record.

The audit covered the 87 entries spanning 2026-10-03 to 2026-10-12. Entries before that range had
already been consolidated and removed by an earlier pass; their mapping is preserved below and is
now the only record of where that material lives.

**Two things were rescued rather than deleted.** The deep-sleep synthesis entry of 2026-10-03
carried a follow-up that had never reached `TODO.md` -- `ARCHITECTURE.md` still describes a removed
in-process plugin facility and a lint gap the workspace-wide Clippy gate closed -- which is now
filed as `architecture-describes-a-removed-plugin-facility`. That entry's own synthesis mapping is
folded into the synthesis table below, and the standalone list is corrected: it previously
described the state *before* those two syntheses existed.

### Journal Section Coverage

| Journal section or range | Durable home |
|---|---|
| `2026-08-24 — Agentic harness adopted from winterbaume` through `2026-08-27 — Work summary, addendum: what changed after the summary above` | [Milestones and System Boundaries](LTM/milestones-and-system-boundaries.md), [Container Representations and Roaring Compatibility](LTM/container-representations-and-roaring-compatibility.md), [Set Algebra Kernels and Cardinality](LTM/set-algebra-kernels-and-cardinality.md), [Chunk Stream Contracts and Lazy Operators](LTM/chunk-stream-contracts-and-lazy-operators.md), [Expression Planning, Statistics, and Segmentation](LTM/expression-planning-statistics-and-segmentation.md), [Storage Format, Index, and Zero Copy](LTM/storage-format-index-and-zero-copy.md), [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md), [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Formal Model and Proof Obligations](LTM/formal-model-and-proof-obligations.md), [Compression Models and Space Economics](LTM/compression-models-and-space-economics.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [TODO](TODO.md) |
| `2026-08-27 — Deep-sleep synthesis of the LTM source topics` through `2026-08-28 — stats.rs removed, folded into LTM` | [Milestones and System Boundaries](LTM/milestones-and-system-boundaries.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Formal Model and Proof Obligations](LTM/formal-model-and-proof-obligations.md), [Compression Models and Space Economics](LTM/compression-models-and-space-economics.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-08-28 — The bitmap kernels vectorized, and what 35x was measuring` through `2026-08-28 — The module surface: 14 public modules to 10, and the compiler drew the line` | [Set Algebra Kernels and Cardinality](LTM/set-algebra-kernels-and-cardinality.md), [Container Representations and Roaring Compatibility](LTM/container-representations-and-roaring-compatibility.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Milestones and System Boundaries](LTM/milestones-and-system-boundaries.md) |
| `2026-08-28 — vshard-map-is-a-modulo was a data-loss bug, and the item said it was harmless` through `2026-08-29 — Client-side fencing, and the one check that is a layer job` | [Storage Format, Index, and Zero Copy](LTM/storage-format-index-and-zero-copy.md), [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Packed Lenses: Matrices, Integers, and Views](LTM/packed-lenses-matrix-bignum-and-views.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Formal Model and Proof Obligations](LTM/formal-model-and-proof-obligations.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `pack/: one strided-packing facility under matrix/ and bignum/` through `2026-08-30 — Relicensed Apache-2.0 -> MIT OR Apache-2.0` | [Packed Lenses: Matrices, Integers, and Views](LTM/packed-lenses-matrix-bignum-and-views.md), [PostgreSQL Extension and Query Pushdown](LTM/postgresql-extension-and-query-pushdown.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Milestones and System Boundaries](LTM/milestones-and-system-boundaries.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) |
| `2026-08-30 — An oracle for the index AM, and a hazard that turned out to be false` through `2026-08-30 — yesnodb is a namespace package` | [PostgreSQL Extension and Query Pushdown](LTM/postgresql-extension-and-query-pushdown.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Formal Model and Proof Obligations](LTM/formal-model-and-proof-obligations.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [Packed Lenses: Matrices, Integers, and Views](LTM/packed-lenses-matrix-bignum-and-views.md), [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md) |
| `2026-08-30 - Deep-sleep synthesis refresh` through `2026-08-30 - The on-disk format is now a standing document` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Storage Format, Index, and Zero Copy](LTM/storage-format-index-and-zero-copy.md) |
| `2026-08-30 - Test plan: WAL generations` through `2026-08-30 - Archive capture retries cannot collide with orphan snapshots` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md), [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md) |
| `2026-08-30 - Test plan: server utility crate boundary` through `2026-08-30 - External database E2E uses one generic fixture surface` | [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md), [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Kubernetes Operator, Failover, and Certificates](LTM/kubernetes-operator-and-failover.md), [PostgreSQL Extension and Query Pushdown](LTM/postgresql-extension-and-query-pushdown.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md) |
| `2026-08-31 - MySQL E2E covers embedded and Flight backends` through `2026-08-31 - Quality Gate: deployed archive on native snapshots and Winterbaume` | [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md), [Kubernetes Operator, Failover, and Certificates](LTM/kubernetes-operator-and-failover.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md) |
| `2026-08-31 - Test plan: ordinal-set literals in the query language` through `2026-08-31 - Test plan: ordinal-set literal client propagation` | [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md), [PostgreSQL Extension and Query Pushdown](LTM/postgresql-extension-and-query-pushdown.md) |
| `2026-08-31 - Quality Gate: Amazon EBS snapshot backend` through `2026-08-31 - Test plan: ECS/Fargate EBS materialization` | [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [TODO](TODO.md) |
| `2026-08-31 - Ordinal-set literals and Flight surface result` | [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md) |
| `2026-08-31 - Correction: archiver-owned deferred EBS materialization` through `2026-08-31 - Local LVM file-bearing snapshot leases` | [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [TODO](TODO.md) |
| `2026-09-01 - Privileged LVM snapshot agent and release-barrier RPCs` through `2026-09-01 - The AWS acceptance harness had leaked into the operator guide` | [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [TODO](TODO.md) |
| `2026-09-01 — The filesystem snapshot backends were never run unprivileged, and two of the three could not have been` through `2026-09-01 — Deferring the btrfs-uapi decision in favour of owning the seam` | [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [TODO](TODO.md) |
| `2026-09-01 — Three E2E images became one, and the identity split that made it possible` through `2026-09-02 — Work summary: the E2E image consolidation, and what the gates cost` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md) |
| `2026-09-02 — The AWS gate's orchestration moved out of shell and into a scenario` through `2026-09-05 — Work summary: the AWS gate's deferred arms, and seventeen live runs` | [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Kubernetes Operator, Failover, and Certificates](LTM/kubernetes-operator-and-failover.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [TODO](TODO.md) |
| `2026-09-05 — The EBS snapshot backend in yesno-operator` through `2026-09-05 — Work summary: the operator arm of the AWS gate, and four live runs` | [Kubernetes Operator, Failover, and Certificates](LTM/kubernetes-operator-and-failover.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [TODO](TODO.md) |
| `2026-09-06 — Sparse base snapshots: not shipping what is not there` through `2026-09-06 — Work summary: sparse base snapshots, and a measurement that needed a room of its own` | [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-06 — The lint gate in CLAUDE.md lints two crates out of fourteen` through `2026-09-06 — Correction: the clippy finding was a rediscovery, and that is the finding` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [TODO](TODO.md) |
| `2026-09-06 — One image for local Docker, ECS, and Kubernetes, cross-built rather than emulated` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [TODO](TODO.md) |
| `2026-09-06 - WAL commit-time stamping, and why it went in a body` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md) |
| `2026-09-06 — yesno-snapshot-agent folded into the unified image, and LVM without emulation` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [TODO](TODO.md) |
| `2026-09-06 - Wall-clock recovery targets, and the ergonomics around them` | [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md) |
| `2026-09-06 — CD: the gate and the publish in one pipeline` through `2026-09-06 — Work summary: one published image, and four ways a multi-arch build lies quietly` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [TODO](TODO.md) |
| `2026-09-06 - Archive retention as a duration, and reachability-based reclamation` through `2026-09-06 — Work summary: point-in-time recovery, in three gated phases` | [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md), [Testing and End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [TODO](TODO.md) |
| `2026-09-06 — Deep-sleep synthesis refresh for recovery and operational evidence` | [Long-Term Memory Index](LTM/INDEX.md) and the synthesis documents it names |
| `2026-09-06 — is-range-empty-short-circuits: range_summary stops at the first set value` through `2026-09-06 — A TODO sweep, and three entries that were wrong about their own subject` | [Set Algebra Kernels and Cardinality](LTM/set-algebra-kernels-and-cardinality.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Formal Model and Proof Obligations](LTM/formal-model-and-proof-obligations.md), [Storage Format, Index, and Zero Copy](LTM/storage-format-index-and-zero-copy.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-06 — The deep gate's three measurement steps had stopped running, and --bin was being added one call site at a time` through `2026-09-06 — CI was a strict subset of the gate, and nothing said so` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Storage Format, Index, and Zero Copy](LTM/storage-format-index-and-zero-copy.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-06 — Benchmarking after the kernel change, and two bench headers describing a crate that no longer exists` through `2026-09-07 — Mask-and-compact, and a threshold that its own success invalidated` | [Set Algebra Kernels and Cardinality](LTM/set-algebra-kernels-and-cardinality.md) and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-07 — Sweep: verifying the commands and examples the backlog tells you to trust` through `2026-09-07 — segmentation-setup-is-unbounded closed: the loss it names no longer exists` | [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Expression Planning, Statistics, and Segmentation](LTM/expression-planning-statistics-and-segmentation.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-07 — Sweep: closing items that are records, and one verified before closing` through `2026-09-07 — Re-measuring a verdict's inputs, and a unit bug in my own parser` | [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) and [Set Algebra Kernels and Cardinality](LTM/set-algebra-kernels-and-cardinality.md) |
| `2026-09-07 — A new finding: endpoint queries materialize the whole posting list` through `2026-09-08 — Auditing the SAFETY-comment discipline, and three checkers that disagreed` | [Storage Format, Index, and Zero Copy](LTM/storage-format-index-and-zero-copy.md), [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md), [Formal Model and Proof Obligations](LTM/formal-model-and-proof-obligations.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-08 — Closed TODO items folded in from TODO.md` through `2026-09-08 — Closed items removed from TODO.md, and the citations repointed` | The source topic documents listed in [Long-Term Memory Index](LTM/INDEX.md) |
| `2026-09-08 — I filed four items as hardware-blocked; the harness already had the hardware` through `2026-09-08 — A container-runtime propagation gate, and two requirements it surfaced` | [Snapshot Leases, Providers, and Privilege Separation](LTM/snapshot-leases-providers-and-privilege-separation.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-08 — The operator gate runs here, and it fails reproducibly` through `2026-09-09 — Operator promotion: the fix, and why the trigger is a state and not a timer` | [Kubernetes Operator, Failover, and Certificates](LTM/kubernetes-operator-and-failover.md) and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-09 — One metrics listener for the life of the process` through `2026-09-09 — The always-identity-argument sweep, and three stale hits` | [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Storage Format, Index, and Zero Copy](LTM/storage-format-index-and-zero-copy.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-09 — Deep gate on the day's changes, and a durability failure that is not a flake` through `2026-09-10 — pitr_retention root cause: a window that promised more than a restore would stage` | [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-12 — fallible-posting-source: a design item that had already been decided` | [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md) and [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md) |
| `2026-09-12 — The space/retention observability decision, and three items it unblocked` | [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), and [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md) |
| `2026-09-12 — The cost model measured, and deliberately not changed` | [Expression Planning, Statistics, and Segmentation](LTM/expression-planning-statistics-and-segmentation.md) and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-12 — Assessed as an OLTP store: what the consistency model actually is` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md) and [Context Eligibility Product Direction](LTM/context-eligibility-product-direction.md) |
| `2026-09-12 — Product direction: an operational context-eligibility plane` | [Context Eligibility Product Direction](LTM/context-eligibility-product-direction.md) |
| `2026-09-12 — Read-your-writes becomes expressible, and three constructions that did not work` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-12 — Consolidated: what this sweep closed, and where each closure's reasoning now lives` | [Long-Term Memory Index](LTM/INDEX.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and the source topic documents named by the section |
| `2026-09-13 — CI had run fifteen times and never passed, and the lint gate could not see why` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-13 — Deep-sleep refresh for visibility, CI evidence, and context eligibility` | [Testing, Gates, and Measurement](LTM/testing-gates-and-measurement-synthesis.md), [System Boundaries, Services, and Integrations](LTM/system-boundaries-and-integrations-synthesis.md), [Durability, Reclamation, Replication, and Snapshot Concurrency](LTM/durability-reclamation-and-concurrency-synthesis.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), and [TODO](TODO.md) |
| `2026-09-13 -- emoji removed from the whole tree, and the rule that keeps them out` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-13 -- a consumer's bit-sliced-lens proposal audited, and Snapshot::key_stream built from its §7` | [Packed Lenses: Matrices, Integers, and Views](LTM/packed-lenses-matrix-bignum-and-views.md), [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Chunk Stream Contracts and Lazy Operators](LTM/chunk-stream-contracts-and-lazy-operators.md), [Expression Planning, Statistics, and Segmentation](LTM/expression-planning-statistics-and-segmentation.md), [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- leaf-search-truncated-suffixes-above-eight-bytes` | [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- dangling-backlog-citations: slugs cited from source that record nothing` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- unwired sweep re-run, and what a one-day-old dead symbol shows` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Chunk Stream Contracts and Lazy Operators](LTM/chunk-stream-contracts-and-lazy-operators.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- dangling-backlog-citations closed: baseline 16 -> 0` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- chunks_remaining was a duplicate, not an orphan` | [Chunk Stream Contracts and Lazy Operators](LTM/chunk-stream-contracts-and-lazy-operators.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- TODO sweep: what it actually produced` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- re-sweep: three of my own eight entries were defective` | [Backup, Archive, and Point-in-Time Recovery](LTM/backup-archive-and-pitr.md), [Network Service, Replication, and Operations](LTM/network-service-replication-and-operations.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- eleven broken doc links, and a lint that was already running` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-14 -- SEGMENT_MIN_CHUNKS has a verified caller, and it is below the gate` | [Expression Planning, Statistics, and Segmentation](LTM/expression-planning-statistics-and-segmentation.md) and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- planner-cost-is-o-chunks re-measured: the cap bounded the shape, it did not change it` | [Expression Planning, Statistics, and Segmentation](LTM/expression-planning-statistics-and-segmentation.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- internal-key-compression closed, and its own falsifier could never have fired` | [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md) and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- the sanitizers do not cover the mmap unsafe, and never did` | [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md), [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- the read-path checksum cache landed, and the check needed an error channel first` | [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md), [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- running the actual gate found two failures my hand-assembled one could not` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- deep-gate validation of the checksum cache, and a third false label` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- WriteBatch::commit was 22x slower on document-major input` | [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), and [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-14 -- concurrent read scaling is bounded by shard count, not cores` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Chunk Stream Contracts and Lazy Operators](LTM/chunk-stream-contracts-and-lazy-operators.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- the checkpoint no longer holds the store lock across its fsyncs` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), and [TODO](TODO.md) |
| `2026-09-14 -- gate-pg run against the committed tree, and it was overdue` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Checkpoint and Commit Lock Contention](LTM/checkpoint-and-commit-lock-contention.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-15 -- distill-2026-09-13-synthesis-findings closed` | Already promoted into `ARCHITECTURE.md`, `OVERVIEW.md` and `QUALITY_GATE.md`; recorded in [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) and [TODO](TODO.md) |
| `2026-09-15 -- CPU contention ruled out by a counter, not a probe` through `2026-09-15 -- it is a lock after all, and shard-invariance never said otherwise` | [Checkpoint and Commit Lock Contention](LTM/checkpoint-and-commit-lock-contention.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md), [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md) |
| `2026-09-15 -- slab-free-leaves-a-stale-bump-pointer: two size classes allocating into one slab` through `2026-09-15 -- the fix had two call sites and one guarded test, and the suite could not tell` | [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-15 -- an audit for sabotage residue, run with a broken pathspec` and `2026-09-15 -- the audit's baseline is itself unverified` | [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-15 -- packed-page-sharing-may-contend-across-keys: measured, and refuted as a runtime cost` and `2026-09-15 -- bounding the verified-region cache` | [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md), [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-15 -- the checkpoint's exclusive hold is input materialization, not tree building` through `2026-09-16 -- reusing untouched leaves without decoding them` | [Checkpoint and Commit Lock Contention](LTM/checkpoint-and-commit-lock-contention.md), [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-16 -- commits own the tail; the checkpoint work is aimed at the worst case` through `2026-09-16 -- the consumer's write amplification is fixed, and the near-miss is the finding` | [Checkpoint and Commit Lock Contention](LTM/checkpoint-and-commit-lock-contention.md), [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-16 -- the same sweep, run on this tree's own recent edits, found a live one here too`, `2026-09-16 -- reading the code rather than the entries`, `2026-09-16 -- the orphaned-comment entry prescribed the wrong remedy`, `2026-09-17 -- five orphaned doc comments, four different repairs` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [TODO](TODO.md) |
| `2026-09-16 -- the memtable write lock is held across disk reads`, `2026-09-16 -- hoisting the commit path's disk reads out of the memtable lock`, `2026-09-16 -- the delete path had the same defect, and my probe misreported it twice` | [WAL, MVCC, Durability, and Concurrency](LTM/wal-mvcc-durability-and-concurrency.md), [Checkpoint and Commit Lock Contention](LTM/checkpoint-and-commit-lock-contention.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-16 -- mechanize the arithmetic, read the judgement` through `2026-09-16 -- the scope of an audit is part of its result` ( the seven audit-method entries ) | [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md) |
| `2026-09-17 -- the slab-reuse fixture, and a calibration that did not transfer` | [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), [Allocation, Reclamation, and Fsck](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-17 -- revisiting per-shard commit parallelism` and `2026-09-17 -- the apply half, and a contaminated measurement that nearly buried it` | [Checkpoint and Commit Lock Contention](LTM/checkpoint-and-commit-lock-contention.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| `2026-09-17 -- bring your own executor: the dispatch escape hatch`, `2026-09-17 -- a batch write for the C ABI`, `2026-09-17 -- the dispatcher reaches C, and a sabotage that failed for the wrong reason` | [Database APIs and Satellite Crates](LTM/database-apis-and-satellite-crates.md), [Testing and the End-to-End Harness](LTM/testing-and-e2e-harness.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [PostgreSQL Extension and Query Pushdown](LTM/postgresql-extension-and-query-pushdown.md) |
| `2026-09-17 -- the doc-warning baseline reaches zero, and CI had drifted again`, `2026-09-17 -- unwired sweep re-run`, `2026-09-17 -- a 105-line integration test that has never run` | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [TODO](TODO.md) |
| `2026-09-17 -- the x86_64 SSSE3 array arm, landed with no speedup figure` through `2026-09-18 -- three ways not to speed up ops::bitmap's NEON kernel` | [SIMD Arch Arms and Kernel Selection](LTM/simd-arch-arms-and-kernel-selection.md), [Set Algebra Kernels and Cardinality](LTM/set-algebra-kernels-and-cardinality.md), [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md), [Storage Format, Index, and Zero-Copy Reads](LTM/storage-format-index-and-zero-copy.md), [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-19 — a consumer's `view_count` declined, because the premise that made it immune to measurement is false` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-19 — `sets` was the third amplification vector, and the fix belongs in two places for two different reasons` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-19 — the set-expression language becomes multi-sorted, and the three view leaves become compositions` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-19 — `map`, the hole, and the sorts that made a facet query expressible` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-20 — Test plan: fail-closed and prefix-bounded key streams` | [chunk-stream-contracts-and-lazy-operators.md](LTM/chunk-stream-contracts-and-lazy-operators.md) |
| `2026-09-20 — expression-level view maps pay for extraction before they pay for their terminal` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-20 — stage 2 fuses view-map terminals before materialization` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-20 — fail-closed and prefix-bounded key streams` | [chunk-stream-contracts-and-lazy-operators.md](LTM/chunk-stream-contracts-and-lazy-operators.md) |
| `2026-09-20 — Test plan: pointwise Boolean view maps` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-20 — stage 3 fuses pointwise Boolean cardinality and rank maps` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-20 — Test plan: general pointwise mapped folds` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-20 — stage 4 fuses general pointwise mapped folds` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Test plan: mapped-select folds` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Test plan: composed cardinality-map normalization` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — stages 5 and 6 close mapped selection and composed cardinality gaps` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — SIMD exploration found a packed-view arm, not a general word-loop arm` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — native intersection counts dominate the next expression opportunity` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Test plan: scalar blocked bitmap intersection counts` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Stage 8a lands scalar blocked bitmap intersection counts` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Test plan: complete native intersection-count traversal` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Stage 8 completes native view intersection counts` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Quality Gate: Stage 8 native view intersection counts` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-21 — Blocked bitmap batches cross the SIMD boundary once` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — JIT fusion measured against the production expression path` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — Cranelift gap traced to non-canonical pairwise IR` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — Cranelift reaches AArch64 steady-state parity` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — Fused bitmap-DAG JIT reaches the Flight expression path` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — Rust 1.95 becomes the shared minimum` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — Rust 1.95 gate results` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — The fused bitmap-DAG JIT moves behind a core feature` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-21 — Flight and Bazel JIT are opt-in` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22 — Quality Gate: remove the temporary `yesno-jit` crate` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22 — Nested fused-DAG AOT/JIT kernel comparison` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22 — The fused bitmap-DAG JIT is ported to x86_64, code generation only` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Test plan for final-prefix view count and JIT module lifetime` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22 — The x86 JIT measurement, and the gate it retired` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Final-prefix count and JIT executable-memory lifetime fixed` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Test plan for automatic JIT admission` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Automatic JIT admission excludes union-draining losses` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Admission regression test-layer follow-up` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Test plan for simple binary automatic-JIT admission` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Binary automatic-JIT admission follows measured shape evidence` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Test plan for seek-driven explicit fused-DAG traversal` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22 — x86_64 automatic admission is enabled` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22: Explicit JIT seeks candidate prefixes` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22 — Codex handoff: native x86_64 validation, and the explicit JIT's selective losses` | [simd-arch-arms-and-kernel-selection.md](LTM/simd-arch-arms-and-kernel-selection.md) |
| `2026-09-22 — Test plan: bitmap-native interleaved view terminals` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-22 — Stage 7a: bitmap-native interleaved cardinalities without SIMD` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-22 Stage 7b test plan: bitmap-native interleaved folds` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-22 Stage 7b: bitmap-native interleaved folds` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-22 — Test plan: SIMD interleaved view terminals` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-22 Stage 7c: NEON interleaved bitmap count and fold terminals` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 Stage 7d: x86_64 interleaved bitmap count and fold terminals` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 Stage 7e: persisted map and fold SIMD measurement` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 Stage 7f: sparse persisted terminals expose the eager boundary` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 — Quality Gate: Stage 7d-7f view terminals` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 — Test plan: extremely sparse persisted view terminals` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 GPU offload for long dense sets: measured, and the answer is conditional` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 The Intel Mac's two GPUs, and what the contrast establishes` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 — Stage 7f: extremely sparse persisted view terminals` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 — Stage 7g measurement: bounded direct rank maps` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 — Test plan: streamed direct view ranks` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 -- The hotspot observer, and what a counter already settled` | [query-hotspot-observation.md](LTM/query-hotspot-observation.md) |
| `2026-09-23 — Stage 7g: bounded direct identity ranks` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-23 -- The capture point, and the identity bug that would have faked an answer` | [query-hotspot-observation.md](LTM/query-hotspot-observation.md) |
| `2026-09-23 -- Ungating the capture point, and what the idle path actually costs` | [query-hotspot-observation.md](LTM/query-hotspot-observation.md) |
| `2026-09-23 -- Publishing through tracing, and bounding what a capture commits to` | [query-hotspot-observation.md](LTM/query-hotspot-observation.md) |
| `2026-09-23 -- Moving the capture point into yesno-core` | [query-hotspot-observation.md](LTM/query-hotspot-observation.md) |
| `2026-09-23 -- `hotspot` must not be gated on a dependency's feature` | [query-hotspot-observation.md](LTM/query-hotspot-observation.md) |
| `2026-09-23 -- Flight write transactions, and four things I got wrong on the way` | [flight-write-transactions.md](LTM/flight-write-transactions.md) |
| `2026-09-23 -- Starting the GPU offload satellite, on branch `gpu-offload`` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- Wiring the accelerator into `count_blocked`` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- CUDA versus OpenCL on GB10: no difference, and what that retires` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- An OpenCL device backend for `yesno-gpu`` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- A gate piped into `tail` reports its own success` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-23 -- The offload path loses end to end, and the reason is structural` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- Reconciling 6.71x with 0.87x: they measured different things` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- The u32-to-u64 accumulate is already vectorized` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- The deferred hook makes offload win, and a 4 MiB allocation nearly hid it` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- `yesno-gpu` renamed to `yesno-opencl`` | [gpu-offload-on-unified-memory.md](LTM/gpu-offload-on-unified-memory.md) |
| `2026-09-23 -- An external audit found three holes in the write transaction, and the server never ran it` | [flight-write-transactions.md](LTM/flight-write-transactions.md) |
| `2026-09-24 -- `patch_chunk`, and the trap it was built around` | [chunk-local-patch-writes.md](LTM/chunk-local-patch-writes.md) |
| `2026-09-24 -- The patch operation cost 39% on the path it does not touch` | [chunk-local-patch-writes.md](LTM/chunk-local-patch-writes.md) |
| `2026-09-24 -- `vec_int_batch` fuses one key and N filters, not N siblings` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-24 -- A consumer's space probe found a comment describing a mechanism we never built` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-25 -- Stage A of arbitrary-precision integers: the sort exists, the transport does not` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-25 -- One set is one integer: `IntLayout` and `IntSink` removed` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-25 -- Signed arithmetic, saturation, and stage B of the expression language` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-25 -- The multi-sorted language gets a transport, and it had never had one` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-25 -- Client parity, a vector sort, folding, and four checks that live outside the loop` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-25 -- Stage C: modular exponentiation, and the first bound that is not about size` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-26 -- Fused big-integer arithmetic was the wrong lever, and two stale rationales` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-26 -- The narrow-width kernels, finished properly` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-26 -- PowMod was already in the clients, and I said twice that it was not` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-26 -- A SIMD kernel for zip/scale, and the 875x it led to instead` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-26 -- SIMD on the array scatter: 1.05x, and 4x from the setup` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-27 -- view_select: the specialisation was fine, the premise was mine` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-27 -- The wide interleaved fold, and a caution of mine that was wrong` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-27 -- sets of 16 and 32: the third structure, and the simplest` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-27 -- The top of the arity range, where a bound stood in for a condition` | [packed-lenses-matrix-bignum-and-views.md](LTM/packed-lenses-matrix-bignum-and-views.md) |
| `2026-09-27 -- Reclassifying unbounded growth under delete churn as a defect` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-27 -- Hole punching, and the plateau that bounded the severity` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-27 -- COMPACT_LIVE_FRACTION is not the blocker, and the value is unchanged` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-27 -- Asked to do a format change that had shipped two weeks earlier` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-28 -- Triaging the dangling citations: 22 became 2` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-28 -- Why evacuation never fires: the trigger, not the threshold` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-28 -- The shard mutex: narrowed, and about 40% of the contention was it` | [chunk-stream-contracts-and-lazy-operators.md](LTM/chunk-stream-contracts-and-lazy-operators.md) |
| `2026-09-28 -- The 40% was my fixture's, not the change's: two frames, one lock` | [chunk-stream-contracts-and-lazy-operators.md](LTM/chunk-stream-contracts-and-lazy-operators.md) |
| `2026-09-28 -- Assessing the hosted-plugin ABI: the engine is ready, the boundary is not` | [hosted-plugin-abi-assessment.md](LTM/hosted-plugin-abi-assessment.md) |
| `2026-09-28 -- Sent the ABI assessment to the wrong haiiie session, for the same reason as the 40%` | [hosted-plugin-abi-assessment.md](LTM/hosted-plugin-abi-assessment.md) |
| `2026-09-28 -- Evacuation was unreachable, and the verdict against it was missing half the trade` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-28 -- Designing the plugin facility, and retracting my own lease recommendation` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- I contradicted a sentence I had already quoted: the lease pins the flock` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- The escalation I invented made things worse in both directions` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- The lane lifetime I picked would have retained the whole scan` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- Shared-snapshot concurrency, and a test that could not have failed` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- Plugin facility, first increment: the core primitive and the C table` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- Exploring dynamic loading: two panic defects, and a linking rule that guards punching` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- The loader, a C fixture plugin, and the server wiring` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- Wiring the leader, and two bugs a weaker test would have shipped` | [hosted-plugin-abi-design.md](LTM/hosted-plugin-abi-design.md) |
| `2026-09-28 -- The out-of-process plugin is mostly already built, and SHM is the wrong tool` | [out-of-process-plugin-via-foreign-reader.md](LTM/out-of-process-plugin-via-foreign-reader.md) |
| `2026-09-28 -- Conceiving the out-of-process payload, after a wrong turn worth naming` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- The IPC channel server, and what it costs against the in-process table` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- Batching answers the primitive question, and two harness bugs answered it wrongly first` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- Sealing the arena, and what portability actually requires` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- The plugin protocol was in the wrong crate, on a rationale that did not apply` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- Wiring the channel into yesnod` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- A policy number written into a structural cap, found by a consumer` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- The five SetSnapshot reads, and where paging is honest versus quadratic` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- A protocol property is not a server property` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- Inline advertised a width it could not encode, and my test could not see it` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- Closing the call-site gap: everything worked and nothing called it` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-28 -- The first daemon smoke test, and the bug it found immediately` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-29 -- a run reached both plugin transports in its stored form, not its documented one` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-29 -- the lean-core dependency guard was red for 25 commits, because only CI could see it` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-29 -- a WAL rotation race, and why it is probably not the archive ENOENT it was found chasing` | [wal-mvcc-durability-and-concurrency.md](LTM/wal-mvcc-durability-and-concurrency.md) |
| `2026-09-29 -- foreign-reader liveness now asks the kernel, not the PID namespace` | [out-of-process-plugin-via-foreign-reader.md](LTM/out-of-process-plugin-via-foreign-reader.md) |
| `2026-09-29 -- slab reuse really did overwrite a held container, and the cost of stopping it was mis-estimated` | [allocation-reclamation-and-fsck.md](LTM/allocation-reclamation-and-fsck.md) |
| `2026-09-29 -- the gate/CI comparison is automated, and it found the two files already agree` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-29 -- the plugin channel is configurable without a config file` | [operator-hosted-plugin-container-plan.md](LTM/operator-hosted-plugin-container-plan.md) |
| `2026-09-29 -- the in-process cdylib plugin ABI is gone` | [removed-cdylib-plugin-abi.md](LTM/removed-cdylib-plugin-abi.md) |
| `2026-09-29 -- a security review, and the one claim in the cdylib removal that was wrong` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-29 -- the rest of the security review, and a deadlock I wrote while fixing it` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-29 -- the re-review, and a test of mine that could not fail` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-29 -- correction: the channel protocol *is* exercised over a real socket` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-29 -- a peer in its own process, which is the only way the liveness claim can be tested` | [plugin-channel-protocol-and-security.md](LTM/plugin-channel-protocol-and-security.md) |
| `2026-09-30 -- the operator can run a plugin peer beside yesnod` | [operator-hosted-plugin-container-plan.md](LTM/operator-hosted-plugin-container-plan.md) |
| `2026-09-30 -- the operator guide is a directory now` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-30 -- Phase 2: the peer's readiness is not the daemon's` | [operator-hosted-plugin-container-plan.md](LTM/operator-hosted-plugin-container-plan.md) |
| `2026-09-30 -- Phase 3: the arena is charged to both containers, not one` | [arena-cgroup-charging.md](LTM/arena-cgroup-charging.md) |
| `2026-09-30 -- Phase 4: the example peer was a worked example of the mistake it warns about` | [operator-hosted-plugin-container-plan.md](LTM/operator-hosted-plugin-container-plan.md) |
| `2026-09-30 -- the-operator-gate-was-red-for-a-week-and-nobody-ran-it` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-30 -- a snapshot is a point in time, and a sidecar starts before the data` | [operator-hosted-plugin-container-plan.md](LTM/operator-hosted-plugin-container-plan.md) |
| `2026-09-30 -- the e2e image recompiled MySQL because one layer held the whole tree` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-30 -- the e2e image cache, measured: 1753 s of artifact builds became 526 s` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-09-30 -- one encoder, two destinations: integrating the haiiie direct-arena patch` | [plugin-shape-performance.md](LTM/plugin-shape-performance.md) |
| `2026-09-30 -- compact WAL chunk images: the record type to do it with already existed` | [wal-mvcc-durability-and-concurrency.md](LTM/wal-mvcc-durability-and-concurrency.md) |
| `2026-09-30 -- three set representations on the Flight wire, and where zero-copy stops` | [database-apis-and-satellite-crates.md](LTM/database-apis-and-satellite-crates.md) |
| `Zero-copy: asked for, and the honest boundary` | [database-apis-and-satellite-crates.md](LTM/database-apis-and-satellite-crates.md) |
| `What is not done` | [database-apis-and-satellite-crates.md](LTM/database-apis-and-satellite-crates.md) |
| `2026-09-30 -- dense spans, Phase 1: the read path, and four latent assumptions` | [contiguous-dense-span-extents-plan.md](LTM/contiguous-dense-span-extents-plan.md) |
| `2026-09-30 -- dense contiguity, landed: the fix was a smaller slot, not a bigger page` | [contiguous-dense-span-extents-plan.md](LTM/contiguous-dense-span-extents-plan.md) |
| `2026-10-01 -- the bitvector wire: Binary not Boolean, and lent not gathered` | [contiguous-dense-span-extents-plan.md](LTM/contiguous-dense-span-extents-plan.md) |
| `2026-10-01 -- the test scratch leak, which filled the disk and failed a gate` | [quality-gates-and-project-tooling.md](LTM/quality-gates-and-project-tooling.md) |
| `2026-10-02 -- three bugs in one borrow path, and only one of them found by me` | [database-apis-and-satellite-crates.md](LTM/database-apis-and-satellite-crates.md) |
| `2026-10-02 -- a windowed read that first read everything` | [database-apis-and-satellite-crates.md](LTM/database-apis-and-satellite-crates.md) |
| `2026-10-02 -- a blocker that was not one, and the other two arms` | [database-apis-and-satellite-crates.md](LTM/database-apis-and-satellite-crates.md) |
| `2026-10-02 -- the quadratic was not the fold, it was the unbounded seek` | [chunk-stream-contracts-and-lazy-operators.md](LTM/chunk-stream-contracts-and-lazy-operators.md) |
| the write wire and its bound; the peer socket can write; the advertised write cap; the differential review of two channel clients; the C ABI's placement; splitting the peer half; filter pushdown and `yesno-eval`; the `pushdown` option; the channel ticket's lifetime; one version per transaction | [Plugin Channel Protocol and Security](LTM/plugin-channel-protocol-and-security.md) |
| `Transport::Channel` for PostgreSQL and the bug the gate caught; transport fidelity in one fixture; `yesno_pg.channel_socket` and its two bugs; the FDW's absent snapshot stability; two limits hiding in a closed entry; paying back the round trip; counting the requests | [PostgreSQL Extension and Query Pushdown](LTM/postgresql-extension-and-query-pushdown.md) |
| the MySQL channel backend and leg; `Backend` widened and the retraction; the four-entry MySQL range-estimate arc | [Client Libraries and Search Integrations](LTM/client-libraries-and-search-integrations.md) |
| the verification cache as a threshold; the checkpoint's exclusive region; the seek loop's ratio; the read/write mix; the published chunk reader; `RwLock` on the segment caches; striping the caches; the shared published view | [Checkpoint and Commit Lock Contention](LTM/checkpoint-and-commit-lock-contention.md) |
| exact top-k offloading; Scaled8 top-k opportunities; the Scaled8 arm's four optimizations; `sdot` and the MSRV bump; row blocking; the missing 56% | [SIMD Arch Arms and Kernel Selection](LTM/simd-arch-arms-and-kernel-selection.md) |
| the unwired sweep's dead-symbol hit; lifting the view intersection strategy; the adversarial review of that diff; the numeric fold's planning cost; cutting the descents; `reaim`'s other two callers; the planner measurement | [Expression Planning, Statistics and Segmentation](LTM/expression-planning-statistics-and-segmentation.md) |
| the numeric fold streams; the machine-integer evaluator and its two mistakes | [Packed Lenses: Matrix, Bignum and Views](LTM/packed-lenses-matrix-bignum-and-views.md) |
| the span API that already existed; the ladder recomputed; nine tautologies deleted; measuring the ladder shift | [Storage Format, Index and Zero-Copy](LTM/storage-format-index-and-zero-copy.md) |
| failing to reproduce the mis-pointed extent, four ways; eliminating reclaim-and-reuse; the inverted path; the entry that was stale with an unopened index | [Allocation, Reclamation and Fsck](LTM/allocation-reclamation-and-fsck.md) |
| real SimHash correlation and the constraint worth more | [Compression Models and Space Economics](LTM/compression-models-and-space-economics.md) |
| seeding a follower from the archive; static archive credentials; follower readiness; the archiver's bare `ENOENT` | [Backup, Archive and PITR](LTM/backup-archive-and-pitr.md) |
| ECS checks the HTTP liveness probe | [Kubernetes Operator and Failover](LTM/kubernetes-operator-and-failover.md) |
| write transaction ownership; the ownership scenario and its reachable limit; the fencing half | [Flight Write Transactions](LTM/flight-write-transactions.md) |
| fixing the checkpointer flake and the control not written down; the transaction verbs | [Testing and E2E Harness](LTM/testing-and-e2e-harness.md) |
| the consumer's own measurement; a host-wide idle gate and a co-tenant; four right numbers and four wrong frames; the quiet-host rule's absence then its wrongness; a gate failure attributed without re-rolling; the error that made its own diagnosis impossible; the load average as the wrong instrument | [Measurement and Investigation Methodology](LTM/measurement-and-investigation-methodology.md) |
| the user-documentation drift audit; four assessments that produced no code; CI red for ten days; two TODO sweeps and the backlog's prose drift; out of disk for nine days; CI green and a refusal that outlived its cause; the Rust-floor checker; the floor checker green at 1.95; verifying to-dos instead of dispatching; re-deriving the unsafe counts; the recount already automated | [Quality Gates and Project Tooling](LTM/quality-gates-and-project-tooling.md) |

### Synthesis Documents

| Synthesis document | Source topic documents |
|---|---|
| [Representation, Format, and Space](LTM/representation-format-and-space-synthesis.md) | `container-representations-and-roaring-compatibility.md`; `storage-format-index-and-zero-copy.md`; `compression-models-and-space-economics.md` |
| [Set Evaluation, Planning, and Packed Lenses](LTM/set-evaluation-and-planning-synthesis.md) | `set-algebra-kernels-and-cardinality.md`; `chunk-stream-contracts-and-lazy-operators.md`; `expression-planning-statistics-and-segmentation.md`; `packed-lenses-matrix-bignum-and-views.md` |
| [Durability, Reclamation, Replication, and Snapshot Concurrency](LTM/durability-reclamation-and-concurrency-synthesis.md) | `storage-format-index-and-zero-copy.md`; `allocation-reclamation-and-fsck.md`; `wal-mvcc-durability-and-concurrency.md`; `network-service-replication-and-operations.md`; `postgresql-extension-and-query-pushdown.md` |
| [Backup, Snapshot, and Cloud Operations](LTM/backup-snapshot-and-cloud-operations-synthesis.md) | `backup-archive-and-pitr.md`; `snapshot-leases-providers-and-privilege-separation.md`; `kubernetes-operator-and-failover.md`; `network-service-replication-and-operations.md` |
| [Testing, Gates, and Measurement](LTM/testing-gates-and-measurement-synthesis.md) | `testing-and-e2e-harness.md`; `quality-gates-and-project-tooling.md`; `measurement-and-investigation-methodology.md` |
| [System Boundaries, Services, and Integrations](LTM/system-boundaries-and-integrations-synthesis.md) | `milestones-and-system-boundaries.md`; `database-apis-and-satellite-crates.md`; `network-service-replication-and-operations.md`; `postgresql-extension-and-query-pushdown.md`; `client-libraries-and-search-integrations.md`; `context-eligibility-product-direction.md` |
| [Plugin Hosting and Isolation](LTM/plugin-hosting-and-isolation-synthesis.md) | `plugin-channel-protocol-and-security.md`; `out-of-process-plugin-via-foreign-reader.md`; `operator-hosted-plugin-container-plan.md`; `arena-cgroup-charging.md`; `plugin-shape-performance.md`; `removed-cdylib-plugin-abi.md` |
| [Query Acceleration Admission](LTM/query-acceleration-admission-synthesis.md) | `gpu-offload-on-unified-memory.md`; `query-hotspot-observation.md`; `simd-arch-arms-and-kernel-selection.md`; `expression-planning-statistics-and-segmentation.md` |

### Standalone Source Topic Documents

These source topics are deliberately not folded into any synthesis:

- [checkpoint-and-commit-lock-contention](LTM/checkpoint-and-commit-lock-contention.md)
- [chunk-local-patch-writes](LTM/chunk-local-patch-writes.md)
- [contiguous-dense-span-extents-plan](LTM/contiguous-dense-span-extents-plan.md)
- [flight-write-transactions](LTM/flight-write-transactions.md)
- [formal-model-and-proof-obligations](LTM/formal-model-and-proof-obligations.md)
- [hosted-plugin-abi-assessment](LTM/hosted-plugin-abi-assessment.md)
- [hosted-plugin-abi-design](LTM/hosted-plugin-abi-design.md)
- [redis-backed-cache-performance-20261002](LTM/redis-backed-cache-performance-20261002.md)

Open follow-ups remain in [`.agents/docs/TODO.md`](TODO.md). See
[`.agents/docs/LTM/INDEX.md`](LTM/INDEX.md) for the complete topic index and the current synthesis
map.

---

## Deep Sleep Consolidation, 2026-10-12

**No new synthesis documents.** All 16 source documents that grew in the preceding `good-sleep`
pass ( 834 lines ) were already sources of one of the eight existing syntheses, or deliberately
standalone. There was no new cluster, and inventing one to balance file counts is the forced
consolidation the skill warns against. What existed instead was **drift**: five syntheses
summarised sources that had materially changed underneath them.

Refreshed, in descending order of drift:

| Synthesis | Sources that grew | Lines |
|---|---|---:|
| [Testing, Gates, and Measurement](LTM/testing-gates-and-measurement-synthesis.md) | methodology, quality gates, e2e harness | 193 |
| [System Boundaries, Services, and Integrations](LTM/system-boundaries-and-integrations-synthesis.md) | PostgreSQL extension, client libraries | 140 |
| [Set Evaluation, Planning, and Packed Lenses](LTM/set-evaluation-and-planning-synthesis.md) | expression planning, packed lenses | 132 |
| [Query Acceleration Admission](LTM/query-acceleration-admission-synthesis.md) | SIMD arms, expression planning | 131 |
| [Plugin Hosting and Isolation](LTM/plugin-hosting-and-isolation-synthesis.md) | plugin channel protocol | 80 |

**Refreshed as facts and guidance, not prose.** These syntheses are 55 to 87 lines against sources
of several hundred each, and they work because `Stable Knowledge` carries one line per durable
fact with the detail left in the source. Restating today's material at source length would destroy
the property that makes a synthesis worth reading, so each gained lines rather than sections.

**Left standalone, deliberately.** `checkpoint-and-commit-lock-contention` ( +65 ) and
`flight-write-transactions` ( +60 ) both grew and both were previously judged standalone.
Contention now overlaps the durability synthesis and write transactions overlap system boundaries;
folding either in would bury a self-contained narrative, so the overlap is named here rather than
acted on.

**No source document was modified or deleted, and `LTM/INDEX.md` needed no edit**: no synthesis
gained a *source*, only facts, and the index's 47 rows still match the 47 documents on disk. A
cosmetic edit to show activity would have been the wrong move.

### Candidates for `distill-memories`

Flagged, not written -- promotion into the canonical documents is that skill's job, and keeping
them separate is what stops a consolidation pass from quietly rewriting them.

- **`ARCHITECTURE.md`**: that leaf planning and the rewrite planner are distinct subsystems, with
  Theorem 7's termination measure binding only the latter's rewrite arms -- the conflation deferred
  a fix for days. And that `Cursor` carries no lower bound anywhere, which is what makes a
  leaf-reach test a soundness condition rather than an optimization.
- **`QUALITY_GATE.md`**: that `.agents/docs` is gate input, so a documentation-only change is not
  exempt, and that a checker anchored on a sentence makes nearby prose load-bearing.
- Already filed as a backlog item rather than a candidate:
  `architecture-describes-a-removed-plugin-facility`.

---

## 2026-10-13 — The Java client gets a live daemon, and the image stops redownloading 1.4 GB

### What the Java client's own gate could not see

`yesno-flight-java/gate.sh` compiles the client, runs its unit tests and runs javadoc. Its only server is a fake in its own test sources, and that fake minted its ticket with `ByteBuffer.allocate( QueryTicket.HEADER_LENGTH )` -- the client's own constant. A fake built from the subject's constants agrees with the subject by construction, which is how the module stayed **green and broken for a week** through the Flight ticket header widening from 40 to 48 bytes while the Go and Python integration suites failed every test.

What landed at the time was a 48-byte hex vector mirrored across the Rust, Go, Python and Java ticket tests. That pins a layout a vector can express. It cannot pin a changed refusal, a changed status code, or a schema whose metadata moved, and it only pins the layout because someone remembers to update all four copies.

`e2e/java/client.py` is the missing half. It starts a real `yesnod` with `srv_start`, hands `flight_location` to a new `java_client()` verb, and checks every observation against Python's own sets before re-reading the same server through the harness's **Rust** Flight client -- two independent implementations agreeing about one server's state. The Java side is a `main` that *prints* and asserts nothing, so the oracle is Python's arithmetic rather than the client agreeing with itself. The one judgement it makes locally is the name of a refusal's status code, which a scenario cannot observe from outside the client.

### The blocker was imaginary, and the real constraint was elsewhere

I had been saying the host has a JRE and no `javac`, so this could not be built here. True of the *host*, and irrelevant: `e2e/Dockerfile` already pulls `eclipse-temurin:21-jdk-jammy`, sets `JAVA_HOME` and `YESNO_E2E_JAVA_HOME`, copies the whole repo to `/workspace`, and carries a built `yesnod`. A JDK, the client source and a daemon to talk to were in one place the entire time.

The real constraint was Gradle. The image's dependency cache is a BuildKit `--mount=type=cache`, so it exists while the image is being built and is gone by the time a gate runs inside it -- a scenario that invoked Gradle would reach Maven Central from inside a gate. So the check is a plain `main` in a `liveCheck` source set, a `liveCheckInstall` Sync task stages its classes and whole runtime classpath at image build time, and the verb runs `java -cp` against an ordinary directory in the image. No Gradle, no JUnit, no network. The `search_*` family does invoke Gradle at scenario time and pays that cost; this one does not.

### Two findings from the first live run, both kept

**Arrow Java folds `FAILED_PRECONDITION` into `INVALID_ARGUMENT`.** I predicted `UNKNOWN` -- reasoning that `FlightStatusCode` has no `FAILED_PRECONDITION` and `StatusUtils` would fall through -- and the measurement said otherwise. The consequence is sharper than the one I guessed: **aborting an already-committed transaction and fetching a malformed ticket are the same status code to a Java caller.** One means the request was nonsense and the other means the request was well formed and the world had moved on, and nothing but the message text separates them. The scenario pins the collapse, with a second assertion that fails if the two ever diverge so the comment cannot go stale silently. This is exactly the class of thing a wire vector cannot express.

**A client cannot observe the teardown of streams it just closed.** The driver read `stats().liveReaders()` before disconnecting and saw **3**, with nothing leaked: the server unwinds those tasks after answering the request. The observation was removed rather than re-baselined to 3, which would have been equally arbitrary and equally racy. `srv_stop`'s `readers_left`, taken after the daemon has drained, is where that question has a settled answer, and the scenario already asserted it.

Of 23 observations, 21 matched on the first live run.

### The image was re-downloading 1.4 GB on every rebuild

Found by rebuilding twice in one day. `search.rs`'s `download_archive` cached the pinned OpenSearch and Elasticsearch tarballs under `crate::scratch_dir( workspace )` -- `.agents-workspace/tmp/search-e2e-cache` -- and `.agents-workspace` is in `.dockerignore`. So the cache was written into the layer that `COPY . /workspace` invalidates, and every source edit re-fetched both archives. **Measured: the second rebuild was served at 350 kB/s, a 37-minute projection, against 11 MB/s an hour earlier.** A build whose duration is set by someone else's throttle is not a slow build, it is an unpredictable one.

Fixed with a `search-archives` stage above the source copy, which is the shape the Dockerfile already uses for every other pinned fixture. Two `ENV` lines set `YESNO_E2E_OPENSEARCH_ARCHIVE` and `YESNO_E2E_ELASTICSEARCH_ARCHIVE`, overrides `search.rs` already honoured, so build time and run time both read the staged copies.

**A stage and not a cache mount, and the reason generalizes.** These archives are consumed at **run** time too -- `search_engine_start` unpacks one per scenario -- and a build-time mount does not exist by then. The Dockerfile already records that same mistake twice about the Bazel caches. A stage's output is copied into the image, which is what run time needs, while its layer is keyed only on its own instructions.

The pinned list moved to `e2e/search-archives.tsv` so the stage and `search.rs` read one table rather than two; a second list would drift in the direction that costs the most, with the stage fetching a stale URL and the harness rejecting the result half an hour into a build. `search.rs` includes it with `include_str!` and parses it strictly, because a lenient parser's failure reads as "no pinned archive for this architecture" and sends the next reader looking at a platform limitation instead of a malformed table. The digest is still verified by the harness on every use including the overridden path, so the stage is a courier and never the thing that vouches for the bytes.

Measured after: the search artifact step went from **203 s to 88 s**, and no longer downloads anything.

### Verified

`./scripts/gate-java.sh` passes ( `ok client.py`, 11 verb calls ). `./scripts/gate.sh` passes, with `yesno-flight-java/gate.sh` reported skipped for want of `javac` on this host, as it always is. `gate-pg.sh` was not run and is not implicated: neither `yesno-core` nor `yesno-flight` changed.

Both new tests are sabotage-checked. Dropping a field from a table row fails `the_whole_pinned_table_parses`; swapping an engine's two architecture rows fails `every_supported_engine_architecture_is_checksum_pinned`, which is why that test asserts the architecture token appears in the file name rather than only that the digest is well formed.

---

## 2026-10-13 — The capability bitmask had drifted in three of four clients, and now it cannot

Filed as a Java defect while writing the live-daemon gate: `ServerStats.java` names two of the server's three capability bits. The survey the entry asked for said it was not Java's defect. `FEATURE_CONTAINER_PUT` ( bit 2 ) landed in `yesno-flight` on 2026-10-03, and the Python, Go **and** Java clients were all never told. For ten days three of four implementations could not name a capability the server advertises on every `stats` call.

### Why that is worse than a missing constant

`ServerStats.features` is not decoration. A client is required to consult it before sending a new `do_put` command, because a server predating a bit reports zero and treats an unrecognised command as insert -- so an unchecked mixed batch has its removals applied as **insertions**, with no error anywhere. The entire mechanism rests on client and server agreeing which bit means what, and nothing was checking that they did.

This is the second instance of one shape. The Flight ticket header widened from 40 to 48 bytes on 2026-09-30, three clients were not widened with it, and the Go and Python integration suites failed every test for a week while Java stayed green because its only server was a fake built from its own constants. The repair then was a 48-byte hex vector mirrored across four test files. That works, and it has exactly the weakness that produced this entry: it holds only while someone remembers all four copies.

### What closes it

`scripts/check-feature-bits.py` parses the bits out of all four sources and fails when the sets or the positions disagree. Three details are the whole value:

* It normalizes case and separators, because Go spells them `FeatureMixedPut` and the others `FEATURE_MIXED_PUT`. That is a real convention difference, not drift, and a checker that called it drift would be turned off.
* It **refuses to pass on a source it found no bits in.** A regex checker's characteristic failure is matching nothing and reporting agreement with an empty set; that is the same "tools that cannot see their subject" failure this tree keeps finding, applied to the tool.
* `yesno-flight/src/lib.rs` is the authority rather than a fifth hand-written list, because that is where the server decides what it implements and what `FEATURES` puts on the wire.

Sabotage-checked both directions: a bit moved to the wrong position, and a bit a client invented. Wired into `scripts/gate.sh` and `ci.yml`, so `check-gate-parity.py` sees it in both -- 21 shared scripts now, up from 20.

### The constant question, answered the other way

The backlog entry asked whether to add a constant for a path no client can take, and leaned towards no: "a constant for a path the client cannot take is API surface with no caller." That reasoning was wrong, and the reason it was wrong is worth keeping. **The bitmask is server capability discovery.** What the server accepts is a fact about the server, and a caller may legitimately want it whatever this client happens to be able to send -- to choose a different tool for a bulk load, to report what a deployment supports, to fail early. The three new constants each say in their own doc comment that they name what the server accepts and that the client cannot build such a batch yet, which makes the honest answer available without implying a path that is not there.

It also makes the checker possible. A deliberate omission would need an exception list, and an exception list is the thing that grows every time someone is in a hurry.

### The gap that remains is bigger than the one that was filed

Container payloads on the write wire measured **64.8x less wire** than one row per set bit, and 1058-1212 ms to 41.0-42.1 ms on a 64-chunk half-dense page. Only the Rust client can send them. Filed as `three-clients-cannot-send-container-batches`, with the note that Java may be the cheap one -- it already depends on `org.roaringbitmap:roaringbitmap` and the payloads are recorded as byte-identical to a `.roaring` file -- and with the prior question that actually decides it: whether any non-Rust caller has a bulk-load shape at all. The 64.8x is nothing to a client inserting a few thousand pairs.

### The gate's own guard fired, correctly

The first full run after adding the step reported `INCOMPLETE: ran 23 of 22 steps` and failed, with every individual check green. `EXPECT_STEPS` is a hardcoded count that exists to catch a gate that stopped early and reported a verdict on a partial run; a new step is indistinguishable from an extra one until someone says which it is. Diagnosed before raising, as the comment beside it demands, and in the easy direction: one new unconditional `check` added deliberately in this commit, so the delta is an addition by construction and counts in both the routine and the deep mode. Raised 22 -> 23 and 28 -> 29.

Worth recording because the guard is easy to read as noise and is not: a checker added without touching that number would have made the gate fail for a reason unrelated to the change, and a checker added while *lowering* it would hide a real early exit.

### The rule

Recorded in `QUALITY_GATE.md` § 2: a constant the wire defines is restated by four implementations, and a convention is not a mechanism. The ticket header, the capability bitmask and the mutation opcodes are all of this shape. **Look for the third instance.**

---

## 2026-10-13 — A Java client can build yesno container payloads with no new encoder

Container payloads on the write wire cost **64.8x less** than one row per set bit, and only the Rust client sends them. The entry I had just filed named Java as probably the cheapest of the three remaining clients, on the grounds that it already depends on `org.roaringbitmap` and that the payloads are recorded as byte-identical to a `.roaring` file -- and told the next reader to **check that claim before budgeting the work**, because "byte-identical to a `.roaring` file" is a statement about the container payload while the batch also carries key, prefix and cardinality columns.

Checked. It holds, and the encoder is free.

### The contract, read out of the decoder rather than the commit message

`codec::decode` wants: an array as `2 * card` little-endian `u16` values, strictly ascending, **no leading count**; a bitmap as exactly 8192 little-endian bytes whose popcount must equal the declared cardinality; a run as a little-endian `u16` interval count followed by that many `( start, len - 1 )` pairs, so `2 + 4 * nruns` bytes. That is the Roaring container layout, which is the whole reason this is possible.

### The public access path is not the obvious one

`RoaringArray.getContainerAtIndex` and `getKeyAtIndex` are `protected`, and `RoaringBitmap.highLowContainer` is package-private, so the route a reader would reach for first is closed. `RoaringBitmap.getContainerPointer()` is public, and `ContainerPointer` happens to expose exactly a yesno row: `key()` for the prefix, `getContainer()` for the payload, `getCardinality()` for the cardinality column, and `isBitmapContainer()` / `isRunContainer()` as the kind discriminator with array as neither. Established with `javap` against the jar already staged in the E2E image by the live-daemon gate, which is what made the check cheap.

### Measured against the shipped decoder, with an independent oracle

A Java `main` built one `RoaringBitmap` spanning three prefixes -- a 4-value array, 9000 strided bits, and two contiguous intervals after `runOptimize()` -- and printed each container's kind, cardinality and hex payload. A scratch crate with a path dependency on `yesno-core` fed each row to `codec::decode`. All three accepted, and the 17 004 decoded ordinals compared equal to a `BTreeSet<u64>` recomputed **in Rust from the same construction** rather than from the dump, so the comparison is against an oracle and not against the thing under test.

### Four traps, and the first one is why the check was worth running

**`serializedSizeInBytes()` is not the payload length.** For an array container it is `2 + 2 * card` -- two bytes more than the values -- so the natural `ByteBuffer.allocate( c.serializedSizeInBytes() )` followed by `buf.array()` appends two zero bytes. The first run produced exactly that: `bytes=10` for a 4-value array where yesno wants 8. The decoder refuses it ( `payload length 10 is not valid for "array" with cardinality 4` ), which is the right failure and is recorded as a negative control, but a reader who trusted the method name would have shipped it. The answer is the buffer's written `position()`.

The other three: `ByteBuffer` defaults to **big-endian** and both formats are little-endian; `runOptimize()` is required or there are no run containers to send; and a 32-bit `RoaringBitmap` reaches only `prefix48 < 2^16`, so the 64-bit domain needs `Roaring64NavigableMap` composed as `( high32 << 16 ) | key`.

### What it settles, and what it does not

It settles the stated risk -- the encoder is free for Java. It does not make the work worth doing: the 64.8x is on the write wire for dense data, and a client inserting a few thousand pairs pays nothing for the pair wire. The prior question stands, and it is a workload question rather than a code one: does any non-Rust caller have a bulk-load shape at all?

It also sharpens the entry in the other direction. **Python and Go have no per-container access to a roaring value**, so for them this is a payload encoder as well as a wire change. Pricing all three together, which the original entry implicitly did, would have been wrong by a wide margin.

Derivation recorded in `LTM/client-libraries-and-search-integrations.md`; the instrument was a scratch crate under `.agents-workspace/tmp/` and is discarded, per the research rule.

---

## 2026-10-14 — The unwired sweep becomes a script, after making its own recorded mistake a third time

`rerun-the-unwired-sweep` is a hand audit that has been run at least six times. It works: it found `Db::open_reader_with_events` within a day of the symbol landing, and it found `KeyStream::chunks_remaining`, whose body production was already writing out by hand three screens below it. The backlog entry records its own construction, both of its controls, two earlier ruler corrections, and ends with a process note saying the author rebuilt the ruler from scratch anyway and got it wrong twice before arriving back at the notes already written there.

I read that note, rebuilt the ruler from scratch, and got it wrong a third time.

### The error

The first run reported two dead symbols: `into_magnitude`, which is on the recorded list and has been read twice, and **`Tree::build_reusing`**, which is not dead at all. It is the **differential oracle** for `build_updating` -- `build_updating_agrees_with_build_reusing` calls it, and `tree.rs` says in so many words that it "remains only for `build_reusing`, which is the differential oracle".

The cause is worth more than the hit. My comment stripper dropped every line beginning with `#`. That is right for shell, Python, YAML and TOML. In Rust `#` opens an **attribute**, so it deleted every `#[cfg(test)]` in the tree. The production/test split collapsed into a single blob, and a symbol whose only caller is a test became a symbol with no caller at all. The first `#[cfg(test)]` in `tree.rs` is at line 132, so the mis-split swallowed the entire file.

**Third error of one family**: a ruler rebuilt by hand, reporting a wired tree as unwired. The previous two were counting bare filename occurrences, and excluding only Markdown when every surviving mention of `miri.sh` outside Markdown is a comment.

### The fix is the mechanism, not the correction

A recorded construction is a convention. Six hand runs and three ruler errors is the evidence that a convention is not a mechanism -- the rule I wrote into `QUALITY_GATE.md` § 2 yesterday, arriving a day later for a different reason.

`scripts/check-unwired.py` now carries both halves, both baselines, and the per-language comment marker with the reason written beside it. One tokenizing pass over the corpus replaced one regex scan per name: **38 s to 0.7 s** for the same answer, which is the difference between a gate step and an errand.

Both baselines shrink and never grow, like `check-r1.py`: it fails on a new orphan *and* on a baselined entry that has gained a caller, so the lists can only get shorter.

### The control the entry was missing

Four controls now, all verified against the real script:

1. a planted orphan **fails**;
2. a symbol called only from a `#[cfg(test)]` module **passes**;
3. a baselined dead symbol that gains a caller **fails**;
4. a baselined script that gains a caller **fails**.

The second is new, and it is the one that matters. The entry's recorded controls were a planted orphan and a known-wired symbol -- both of which my broken ruler passed, because it was wrong only about the *boundary between production and test*, not about presence. A control has to separate "no caller" from "no production caller" or it cannot see this class of error at all. That is the transferable part: **a control must discriminate the distinction the checker exists to make, not merely prove the checker reacts to something.**

### The sweep's actual result, which is quiet

Scripts half reproduces the recorded result exactly -- 39 considered, 3 never invoked, all three already explained, no action -- and the two scripts added the day before are correctly seen as wired. `pub fn` half: 86 files, 821 declared, **1 with no caller anywhere**, 115 test-only. The one is `into_magnitude`, already recorded. No new dead symbol has appeared.

### One rule I broke

Restoring a sabotaged file during the controls, I used `git checkout -- <path>` once. The standing rule in this repository is not to, because another agent may be working in the same checkout. No harm done -- the file was restored and `git status` confirms the tree is clean -- but the correct move was the backup copy I used for every other control, and I should not have reached for the other thing.

---

## 2026-10-14 — The cost model was being taught to predict a defect

`cost-model-cannot-see-materialization` records that `cardinality_cost` rates `And( ¬p, ¬q )` and `¬( p ∪ q )` equal while they differ 214x in execution, and concludes that "what is needed is a cost model that charges an operator for operands it must materialize, which is a real modelling change". A later pass measured a ten-shape corpus, found a second inversion family, and sharpened the prescription to "a second dimension ... keyed on the materialized cardinality".

I rebuilt the corpus to get before-numbers for that change. It refuted the prescription and relocated the defect.

### Materialized cardinality is not the key, and the corpus says so

`And( dense, dense )` materializes **131 072 ordinals in 17 ns**. `And( ¬p, ¬q )` materialized the same 131 070 in **46 981 ns**. Same quantity, 2 700x apart. Draining each operand on its own says why: a **stored** chunk costs 15-32 ns to produce *regardless of cardinality* -- `dense`, one chunk holding 65 536 ordinals, drains in 32 ns -- while a **complement** chunk cost 23 502 ns. The question was never how much gets built. It was what builds it.

### What built it slowly

`Not::produce` builds its window as a one-interval `Run` and calls `and_not( universe, input )`. `mixed::try_apply_array_run` has a fast arm for `AndNot` **only when the array is the left operand**, so `Run \ Array` falls through to bitmap expansion, and the bitmap result is re-encoded by `Container::optimize`.

Timed directly: **`optimize` on a 65 535-bit bitmap was 23 292 of the 23 424 ns**, and cloning its 8 KiB of words was 90 ns, so this was not memory traffic. `BitmapContainer::runs()` short-circuited all-**zero** words and then tested all 64 bits of every other word. A dense bitmap has no zero words, so it paid 65 536 bit tests at ~0.36 ns each.

**`run_count()` was already word-wise**, using `( x & !( x << 1 ) ).count_ones()`. The two functions compute the same structure. That asymmetry was the whole defect: one counted runs in 1 024 word operations while the other enumerated them in 65 536 bit tests.

### The fix, and what it is worth

`runs()` is now word-wise too: per word it pairs the run **starts** `x & !( x << 1 )` with the run **ends** `x & !( x >> 1 )` and advances with `trailing_zeros`, so the inner loop runs once per run rather than once per bit. Bit 63 is suppressed from `ends` when the next word's bit 0 is set, which is what keeps a 1 024-word span one maximal run instead of 1 024.

```text
  measurement                      before      after   factor
  optimize( bitmap, 65 535 bits )  23 292 ns  2 848 ns    8.2x
  and_not( Run, Array )            23 424     2 974       7.9x
  drain !p, 1-chunk window         23 528     3 063       7.7x
  And( !p, !q ) 1-chunk            46 981     6 127       7.7x
  And( !p, !q ) 32-chunk          423 925    56 244       7.5x
```

Every shape with no complement in it is unchanged within noise -- `And( p, q )` 27 781 -> 27 639, `Or` 24 173 -> 24 537, `Xor` 24 057 -> 23 993 -- which is the control that says this is the path it claims to be.

The gain is not confined to complements. `optimize` runs on every mixed-kernel result, so any dense bitmap that re-encodes as runs was paying this.

### The test is the old implementation

`word_wise_runs_agree_with_the_per_bit_oracle` keeps the per-bit loop `runs()` replaced and asserts the two agree, over all-ones, a single cleared bit at position 0 / 63 / a word boundary, runs ending exactly at bit 63, alternating bits, single bits at each end, and a deterministic pseudo-random spread. It also cross-checks `run_count()` against the length of the runs it would enumerate, which nothing did before, and asserts every emitted pair is non-touching so a correct *count* cannot stand in for maximality.

Four sabotages, each failing it and each restored byte-identical: dropping the next-word suppression, treating bit 0 as a new start when a run is open, forgetting to carry an unterminated start, and an off-by-one on the run end.

### What this leaves

The entry survives: the model still rates the De Morgan pair equal and they still differ. But **24.5x, not 187x** -- a seventh of the prize the modelling change was being justified against, and the second inversion family has shrunk on its own too ( `And( p, q )` against `Or( p, q )` is 1.15x in runtime now, not 3x; the 4x is a pricing difference, not a runtime one ). Re-derive before pricing that work.

What remains on the fast path is filed as `run-minus-array-expands-to-a-bitmap`: the missing `Run \ Array` arm is still 2 974 ns against 17 ns for the array-on-the-left pair, about 300x, with the generic kernel available as the differential oracle the crate's own policy promises.

### The order of the questions

Two sessions went into designing a cost model faithful to an execution cost that was a defect. A cost model's job is to predict what the engine does; before making it predict an expensive operation faithfully, check that the operation has to be expensive. The neighbouring entry already had the slogan -- *ask what is refusing before asking what is imprecise* -- and this is the same shape with "slow" in place of "refusing".

---

## 2026-10-14 — I pushed a red gate, and the reason is the lesson from the commit that broke it

`9c09ab8` added `scripts/check-unwired.py` and a gate step for it. I ran `scripts/gate.sh` before pushing and it passed. The next full run, on a clean tree, **failed** — on that step, with three false positives:

```text
  scripts/fmt-scoped.py is baselined as uninvoked but now has a caller
  scripts/gate-mount-propagation.sh is baselined as uninvoked but now has a caller
  scripts/miri.sh is baselined as uninvoked but now has a caller
```

### Why the verifying run could not see it

The checker's corpus is `git ls-files`. When I validated it, `check-unwired.py` was **untracked**, so it was not in its own corpus. The commit made it tracked, and its `BASELINE_SCRIPTS` dictionary — which names every script it baselines, in string literals no comment stripper removes — started counting as a caller of each one. The baseline is a statement *about* invocation; the checker read it as an invocation.

So I verified the tool in a state it would never be in again, and the first state it could never be verified in was the one it shipped in. **A checker whose corpus is the tracked tree has to be validated from inside the tracked tree.**

That is the same failure as the ruler bug in the same commit, one level up. There I wrote that a control must discriminate the distinction the checker exists to make. Here the missing control was the file's own tracked-ness, and I did not think to vary it because the tool worked.

### The second bug, which is plainer

```text
  ./scripts/gate.sh: line 547: pub: command not found
```

The step title was `step "... every core `pub fn` called"`. Backticks inside a **double-quoted** shell string are command substitution, so the gate ran `pub fn` as a command on every invocation. Harmless only because no `pub` exists on the path. The header printed as "every core  called", which is the visible tell I walked past in the passing run — the substitution had already eaten the words before I read the output.

### Fixes, and the controls that now hold them

The step title is single-quoted. The checker excludes its own file from the invocation corpus, with the reason written beside it.

Two controls, both run with the file tracked this time: removing the self-exclusion reproduces all three false positives exactly, and a baselined script that gains a **real** caller still fails. The second is the one that matters — excluding a file from the corpus could easily have blinded the shrink-only direction, and it does not.

### What to carry

Two things. **Read the header a passing step prints**, not just its verdict; "every core  called" was the bug announcing itself in the run I accepted. And when a tool's input is the repository state, the states to vary include *whether the tool itself is committed* — which is invisible from inside a working tree where it already is.

---

## 2026-10-14 — The archive ENOENT was a shared temporary, and the path it finally printed said so

`the-archive-sidecar-fails-with-enoent-under-load` had been open since 2026-09-28: `pitr_retention.py` and `archive.py` failing at `srv_archive_wait` with a bare `No such file or directory ( os error 2 )`, 0 reproductions in 26 isolated runs, two sessions of reading, and a recorded "strongest suspect" that turned out to be innocent.

It failed a third time, in a routine gate run, and this time it named its file:

```text
  cannot rename the state temporary
    '.../archive-work/.state.pb.partial': No such file or directory ( os error 2 )
```

That was the whole investigation. The 2026-09-29 note had asked only that the next occurrence capture the path, and `archive::ctx` was added for it; the named path identified the defect in about ten minutes of reading.

### The defect

`write_local_state` writes to a temporary and renames. Its temporary was derived from the **target's** file name -- `.{name}.partial` -- so it was one name per *path*, not one per *call*.

The sidecar spawns a `wal_loop` **per shard** plus `event_loop`, `term_loop`, `writer_lease_loop` and `retention_loop` into a single `JoinSet`, and four of those call `publish_state` on the same `runtime.local_state`. Two concurrent writers therefore created, wrote and `sync_all`'d the *same* temporary. Whichever renamed first took it away; the other's `rename` failed `ENOENT` **on a file it had itself just synced a microsecond earlier**. In the local-objects mode every e2e scenario uses there is nothing to serialize them: that arm is a plain `put`, with no writer-lease renewal and no compare-and-swap.

### Why it never reproduced

Every reproduction attempt re-ran the *scenario*, and the scenario's concurrency is incidental to the bug. The window is the few microseconds between one writer's `sync_all` and its `rename`; two publishers almost never land inside it, and 26 runs of a workload that happens to produce two publishers is a poor way to sample it.

Sixteen concurrent `write_local_state` calls against one path reproduce it **deterministically in 20 ms**, with the identical message. That is the regression test.

### The fix

A per-call temporary -- `.{name}.{pid}.{seq}.partial`, following `capture_target`'s naming for the same reason -- and removal of the temporary on any failure, since a per-call name cannot be reused and would otherwise accumulate in the work directory. The test fails under a sabotage restoring the shared name, with the original error.

### Two things to carry

**The strongest suspect was wrong, and it was a good suspect.** The entry named the direct-path snapshot flow and `remove_staged_base` -- "a lease release or checkpoint cleanup landing between the two is exactly a bare `ENOENT` on a path the sidecar never chose". It reads well and it is false: `remove_staged_base` removes `work_dir/base-...`, a subdirectory, never the work directory the state file sits in. The `NotFound` tolerance added for it on 2026-10-11 is correct on its own terms and fixed nothing here. A plausible mechanism that explains a symptom is not evidence for it, and the cost of treating it as evidence was two sessions.

**Diagnosability beat reproduction, and it was much cheaper.** 26 attempts to reproduce yielded nothing. One `map_err` adding the path turned the next occurrence into a ten-minute read. When an error can arise from several places and says which only by luck, spend the effort on making the next sighting informative rather than on making it happen again -- which is what the entry itself concluded on 2026-09-29, and it was right.


---

## 2026-10-14 — Four serial fetch loops on the restore path, and the one that was hiding

A consumer suggested that letting a follower retrieve the base archive *incrementally* would cut boot time. Reading the path to evaluate that found something simpler and larger: **every object fetch on the restore path was a plain `for` loop with an `.await` inside**, so a restore paid one full round trip per object, in series.

### What the audit found

Four loops, and the first pass over the code only saw two of them:

| loop | shape |
|---|---|
| `load_wal_descriptors` | one `get_bytes` per `.wal.pb` across the whole retained WAL history -- many small objects, pure latency |
| `list_bases` | one manifest fetch per retained base |
| `materialize_base` | one `shard-NNNN.yno` image per shard -- few, large |
| `assemble_wal` | per shard, each walking its own fingerprint chain |

The widest is `load_wal_descriptors`, and it is the one that was missed on the first read. Earlier in the same session I had characterized the base as "a few large objects, so per-object latency is negligible" -- true of `materialize_base`, and wrong about the path as a whole, because the *descriptors* are the many-small-objects case and they are fetched separately.

### The change

All four now run at `ARCHIVE_FETCH_CONCURRENCY`, with two deliberate choices.

**`buffered`, not `buffer_unordered`.** Results and errors arrive in the order the serial code produced them, so nothing downstream reasons about completion order and a failure still names the first offending object in listing order. The concurrency is identical; only the retirement order differs.

**Eight, deliberately modest.** The caller is usually a follower booting, and a cluster restart boots all of them at once. A large per-follower fan-out turns a recovery into a thundering herd against a single object-store prefix. Eight hides latency without being a load generator.

Within a shard the WAL walk stays sequential: the next object is selected by the *current* fingerprint, so there is nothing to overlap. The loop body became `assemble_shard_wal` unchanged; shards are independent because each writes its own `shard-NNNN.wal`.

### What was left alone, and why it is a decision rather than an omission

`bootstrap_shard`, the leader-driven path, is serial across shards too. It is **not** parallelised here. It opens with `check_leader`, which mutates `FollowerClient::adopted` and `term` and carries the comment "Before a byte is written, not after: this is the whole point." Concurrent shards either race that adoption check or require hoisting it out of the loop -- and hoisting turns a per-shard fence into a per-bootstrap one, so a leadership change mid-bootstrap is no longer caught between shards. The MANIFEST fence still sits behind it, but that is a semantic change to a fencing path in replication and belongs to whoever owns the failover contract, not to a performance pass.

### On the original claim

Worth recording because the question was asked and answered rather than acted on blind. "Incremental retrieval" has three readings and they do not fare alike. *Resumable* helps only the retry path -- though an interrupted seed does re-download everything today, since `restore_to` refuses an existing target and `create_staging` mints a fresh directory per attempt. *Lazy or demand-paged* fights three invariants: `inspect_base` verifies the whole base against its manifest, recovery must land exactly on the selected version, and readiness requires a full replication pass -- so it would defer precisely the bytes a read-serving follower exists to serve. *Delta* already exists under another name: a follower that keeps its MANIFEST never refetches the base and closes the gap by WAL.

None of the three touches `sync_tree`, which fsyncs the whole restored tree before publication, or the first full replication pass that gates `/readyz`. **Where boot time actually goes is still unmeasured**, and the parallelism above was taken on the separate ground that independent network transfers running in series is a defect whatever the profile says.

---

## 2026-10-14 — Where the restore path's concurrency stops, and the rule that put it there

Asked whether the tree uses tokio, after the four serial fetch loops were parallelised. It does, in a shape worth writing down, and the answer turned up the limit of the change made an hour earlier.

### The layering is enforced, not merely intended

`yesno-core` has **no tokio**, and the `lean-core` CI job fails if `cargo tree -p yesno-core -e normal` so much as mentions `tokio`, `tonic`, `prost` or `arrow-flight`. Async starts one layer out, in `yesno-server-utils`, `yesno-server` and `yesno-e2e`, and every binary entry point is `#[tokio::main]` or an explicit `Runtime::new()` -- multi-thread in both cases.

### The consequence for the change just made

`buffered( 8 )` is concurrency on one task, not parallelism across threads. For network fetches that is exactly right: the reactor drives the sockets and eight requests are genuinely in flight. But `WalWriter` lives in `yesno-core`, so `open`, `append_frames_at` and `sync` are **synchronous by construction** -- the lean-core rule makes them so -- and `assemble_shard_wal` alternates an awaited fetch with a blocking write. Eight of those futures now share one task, so while one shard writes, the other seven cannot issue their next fetch.

Never worse than the serial loop it replaced, which made the same blocking calls with nothing to lose. But the eight-way figure overstates what was bought, and the overstatement is the thing to record. Filed as `the-restore-path-makes-blocking-core-calls-inside-async`.

### Two things the audit corrected about itself

**`materialize_base` has the same shape and is already clean.** `download_base_file` writes through `tokio::fs`, and its one synchronous call -- `inspect_base` -- sits *after* the join rather than inside it. So the defect is one function, not a property of the file, and a sweep that stopped at "restore.rs has zero `spawn_blocking`" would have proposed four changes where one is warranted.

**The usual reason for `spawn_blocking` does not apply here.** It is normally about not starving a reactor that is also serving queries. A restore never shares a runtime with serving traffic: `yesno-server` runs the seed as a **separate helper process** ( `tokio::process::Command`, `seed-follower` ) before it starts serving, with the comment that the seed can outlast Kubernetes' liveness window, and `yesnoctl restore` is a one-shot CLI. So the cost is confined to the restore's own overlap. That is a smaller claim than the one worth making before checking, and it is why the entry asks for a measurement rather than a patch -- the fix is worth nothing if the loop is mostly network.

The same reasoning retires three other call sites before anyone spends time on them: `restore_to` runs `materialize_base`, `assemble_wal`, `plan_and_cut`, `Db::open_replica` and `sync_tree` strictly in sequence, so moving any of them to a blocking thread adds a hop and overlaps with nothing.

---

## 2026-10-14 — `Run \ Array` gets its arm, and a bimodal probe nearly sold me a regression

`mixed::try_apply_array_run` had a fast arm for `Array \ Run` and none for `Run \ Array`, so the latter expanded the run into 1 024 words, cleared a handful of bits, and asked `optimize` to find the intervals again. That is exactly what `Not::produce` computes for every complement chunk: a one-interval window minus the input.

### The numbers

A/B on one tree -- the arm present, then the same tree with its result discarded through a `black_box` filter -- six processes per arm, modes reported.

| | arm off | arm on | |
|---|---|---|---|
| `and_not( Run[0..65535], Array[0] )` | 2 978 ns | **30 ns** | 99x |
| `And( not p, not q )`, 1-chunk window | 6 140 ns | **223 ns** | 27.5x |
| `And( not p, not q )`, 32-chunk window | 56 300 ns | **3 120 ns** | 18x |
| `not ( p or q )`, 1 chunk | 251 ns | 249 ns | unchanged |
| `not ( p or q )`, 32 chunks | 697 ns | 694 ns | unchanged |

The last two rows are the control and had to come out flat: `Not::cardinality_dyn` counts the window width and subtracts the inner cardinality, so it reaches no set kernel at all.

### Where the cost actually was

Not the word loop. The probe prices `optimize` on the resulting 65 535-bit bitmap at **2 840 of the 2 978 ns** -- a popcount, a `run_count` and a `runs()` across 1 024 words, to recover the single interval the operands had already described. Building words to describe an interval and then searching the words for the interval is the whole defect; the direct arm is `O( nruns + |array| )` and never builds them.

This is **not** an argument for dropping `optimize` from the expansion path, which is what stops an 8 KiB bitmap being stored for a handful of intervals. The neighbouring bitmap x run arm's cheaper `ensure_demoted` is a different trade, not a correction to this one.

### The cap is load-bearing, which took a specific construction to show

Above `RUN_MAX_INTERVALS` the arm bails to the word expansion. The obvious test -- 4 096 points out of the full chunk -- does not prove the cap is needed, because at 4 096 intervals `optimize` demotes the run to a bitmap anyway and removing the cap changes nothing observable.

The window where it bites is narrower. `optimize` switches encoding only on a 12.5% saving, so it keeps a run until `2 + 4n >= 9363`, that is `n >= 2340`, while the writer refuses to emit more than 2 032. Between those two numbers nothing downstream corrects an over-long run. 2 200 points out of the full chunk lands there, and that is the case the test pins; raising the cap fails on it and on nothing else.

### Two corrections the work made to itself

**The random generator was testing an input no container holds.** It built intervals separated by a gap of one, which `validate` rejects as adjacent, and the first run failed on its own operand rather than on the kernel. The generator now leaves a gap of two and asserts both operands validate before comparing -- a disagreement on an impossible input says nothing.

**The probe is bimodal, and it briefly showed a regression in a shape the change cannot reach.** The first A-B-A-B read `not ( p or q )` at 248 ns with the arm off and 521 with it on, reproducibly across both phases. Measuring that shape first in its own process reproduced it. A null edit -- twelve dead `#[inline(never)]` functions added to the same module -- produced **516 and then 253 from the same binary**, which is what settled it: one process in roughly eight lands at twice the modal figure, and a median of seven samples *within* a process cannot see it because the process is the bistable unit. Both arms exhibit it.

Carry this: an A/B whose two sides differ by less than about 2.5x on this host is not measurable from one process per arm, however clean the interleaving looks. The 99x and 27.5x figures survive it comfortably; the 2x "regression" was the artifact, and I spent four experiments before testing the null edit that would have ruled it out first.

---

## 2026-10-14 — The flock holder was a forked child, and the failing build said so all along

`a-dropped-db-may-not-have-released-its-flock` had two gate sightings, 0 in 24 direct reproduction attempts, and a plan that amounted to waiting for a third. It is closed instead, with a reproduction that runs in under a second.

### The mechanism

`flock` attaches to the open file **description**, not to the descriptor. `fork` gives the child a descriptor onto the same description, and Rust's `O_CLOEXEC` closes it at `exec` -- not at `fork`. So between those two points a spawned child holds the database's directory lock, and a `try_lock` in the parent sees a genuine second holder and is right to report it. The holder is our own child, it is already leaving, and nothing the caller is told can be acted on.

### What pointed at it

Not more sampling. The entry recorded that both failures were in the `cargo test -p yesno-core --features jit` step and treated that as a fact about which binary to re-run. The useful question was what is *different* about that binary: it is the only one carrying `jit::tests::jit_cache_drop_reclaims_executable_mappings`, which re-runs the test binary as a child process while every other test in the binary runs beside it.

### Measured, 200 close-then-open sequences per arm

| arm | reopens refused | any open refused |
|---|---|---|
| no child processes ( control ) | 0 | 0 |
| one `/bin/true` every 10 ms | 3 ( 1.5% ) | 109 |
| four spawners, continuous | 5 ( 2.5% ) | 193 |
| `pre_exec` sleep of 20 ms | 200 ( 100% ) | 200 |

The control is what makes this evidence. The first-open column is larger than the reopen column throughout for a mechanical reason worth stating: once a child holds the lock, *both* opens of a cycle fail and the loop spins, so folding the two together would have reported 98% and overstated the thing by a factor of forty.

### It is a product defect, not a test artifact

The entry filed it that way round and was right. `yesno-server`'s snapshot providers spawn `mountpoint` and the LVM and EBS tools while the database is open, so an open racing one of those is refused naming a holder that is about to cease to exist -- an unattributable error of exactly the kind `follower.rs` and `plugin.rs` already have comments about.

### The fix, and why it does not overturn the decision it touches

`acquire_lock` now tries `LOCK_ATTEMPTS` ( 10 ) times `LOCK_RETRY_GAP` ( 5 ms ) apart. The in-function comment it replaces argued for non-blocking on the grounds that "blocking here would hang a caller with no way to know why", and that still holds: this is bounded, it still reports, and 45 ms is three orders of magnitude past a `fork`-to-`exec` while failing a genuinely contended open promptly -- which the follower, plugin and lifecycle paths all depend on, since each reads a persistent `AlreadyOpen` as "a peer still has the directory".

End to end: **42 707 spawns and 0 refusals**, against 2.5% of reopens before. Both halves are pinned by one test, because they pull opposite ways -- a holder that leaves must be waited out, a holder that stays must still be reported -- and it fails under both sabotages, one attempt and no sleep. The test stands a second `flock` on the same `LOCK` file in for the forked child: the same thing from the lock's point of view, and it needs no `unsafe` and no subprocess.

### Three things to carry

**Diagnosability was the right investment and was not sufficient.** The 2026-10-12 split of `WouldBlock` from `LockUnavailable` was correct, and this entry's plan rested on it: wait for a third sighting and let it classify itself. A third would have said `AlreadyOpen` -- truthfully, a real holder existed -- and still not named a forked child. The entry's other instruction, to run `fuser` against the directory on the next occurrence, would most likely have found nothing, because by the time anyone looked the child would have `exec`ed. Contrast the archive ENOENT, where one `map_err` carrying the path turned the next sighting into a ten-minute read: there the missing information was *in* the error, here it was in the process tree a millisecond earlier.

**"Which binary" and "what is in that binary" are different questions.** Four reproduction campaigns were run against the right binary and found nothing, because re-running it does not reproduce a race between two of its tests at the density needed. Reading what else that binary contains took one grep.

**A live `Snapshot` does hold the directory lock**, which is worth knowing independently: five descriptors remain open after `drop( db )` and a reopen is refused until the snapshot drops. That is by design -- `Snapshot` and `ReaderSlot` are the only things outside tests that clone `Arc< DbInner >` -- and it means the entry's leading suspect was genuinely reachable. It was simply not what happened, because the failing test takes no snapshot before its drop and no production path in `db/mod.rs` takes one at all.

One exposure remains and is stated rather than fixed: a child that forks and never `exec`s holds the lock indefinitely, and the retry only delays the report by 45 ms. That is correct -- there really is a holder -- but an operator reading `AlreadyOpen` should know a stray child can be the one holding it.

## 2026-10-14 — A restore is 92% holes, and the WAL walk was serial for a reason that did not apply

Two TODO entries were parked on the same measurement and said to take them together: `where-follower-boot-time-actually-goes-is-unmeasured` and `the-restore-path-makes-blocking-core-calls-inside-async`. Taken together, the measurement closed the second, inverted the first, and found a third thing neither had named.

### The construction

A scratch scenario under `.agents-workspace/tmp/` ( not admitted to `e2e/scenarios/`: its assertions are about timings, not about the crate ) launches a leader, starts the shipped sidecar against a `file://` archive, checkpoints to root a base, commits 200 transactions of 32 keys across 4 shards, waits until the restore window stops advancing, and then restores to the tip through `srv_restore`, which is `restore_to` in process. `restore.rs` was instrumented with stage timers, measured, and the instrumentation removed; the original was kept in the scratch directory and copied back, so what shipped was re-derived from the pristine file rather than un-edited.

### The split

Four shards, 6 401 keys, 8 000 WAL objects of retained history, release build, mode of five runs:

| stage | before | after |
|---|---|---|
| base selection | 105 ms | 110 ms |
| materialize base | 4 150 ms | 3 090 ms |
| assemble WAL | 280 ms | 250 ms |
| plan and cut | 1.1 ms | 1.1 ms |
| recovery replay | 7 ms | 6 ms |
| `sync_tree` | 5 ms | 5 ms |
| **total** | **4 500 ms** | **3 470 ms** |

**Materializing the base is 92% of a restore, and the base is almost entirely holes.** A shard image is grown to a whole 1 GiB mmap segment by `set_len`. Measured on the leader: 1 and 2 MiB allocated against an apparent 1 GiB each. Measured on the restored copy, before: **1 GiB allocated each, 4.00 GiB in total**, for a database holding a few hundred kilobytes of state. The restore was writing back every zero.

`LTM/network-service-replication-and-operations.md` already carries the rule as policy -- "Do not materialize sparse holes on the wire or in follower storage" -- and the replication bootstrap path implements it in both directions. The archive restore path violated it in both. Setting the length first and writing only non-empty 1 MiB windows takes the restored allocation to **5.0 MiB**, 818x less, and the stage to 3.09 s. The transfer is unchanged and that half is filed as `the-archived-base-object-still-carries-its-holes`: the archive object *is* the file, its `size` and `crc32c` are the file's, and shipping only the non-empty runs is a `SCHEMA_VERSION` change rather than a write-side one.

### The entry that asked the right question about the wrong line

`the-restore-path-makes-blocking-core-calls-inside-async` named one candidate and insisted on measuring it first. It was right to: over 8 000 objects, `append_frames_at` totalled **10.5 ms** and `sync` **24 ms** against a restore of 8 461 ms. **0.4%.** `spawn_blocking` around those writes was not worth the `'static` closure it would need, and the entry is closed as not-taken rather than as done.

What the same instrumentation showed was that the *fetches* those writes were stalling totalled 2 017 ms -- and that they were serial within a shard. The 2026-10-14 entry that parallelised the other four archive fetch loops had written of this one that "the next object is selected by the *current* fingerprint, so there is nothing to overlap there". **That is true of the descriptor chain and irrelevant to the bodies.** `load_wal_descriptors` fetches a descriptor for every object in the retained history before the walk begins, so the chain is resolved entirely from memory and the whole fetch order is known up front. Only the bodies cost round trips.

`chain_objects` now resolves each shard's chain as a pure function, and every shard's bodies go through **one** `buffered( ARCHIVE_FETCH_CONCURRENCY )` rather than one per shard. One shard, 2 000 objects, `file://`: **770 ms to 240 ms, 3.2x**. At four shards it is 280 to 250 ms, because four-way concurrency was already there and a local store has no latency left to hide -- which is the direction that matters, since a network store has more to gain, not less.

Resolving the chain first paid twice more. A forked or short history is reported **before a byte is downloaded**. And the per-step `filter` over the shard's whole listing was **quadratic in the retained history** -- 8.5 ms of pure comparison at 2 000 objects, 126 ms at 8 000 -- for a walk that visits each object once; it is an index lookup now, and a cycle in the listing is bounded and reported rather than walked for ever.

### Two notes on method

**The first run said the fix was a 2.7x regression.** Materializing the base went 7.0 s to 19.2 s. It was a debug build: the all-zero scan is a byte loop, `-O` vectorizes it and `cargo run` without `--release` does not. The `Run \ Array` probe earlier the same day taught variance within a process; this one is about the profile the measurement is taken in, and the same discipline caught it -- repeat, and do not conclude from a pair of runs. In release and warm, baseline materialize still ranged 4.09 to 5.89 s across five runs, so a single pair could have been made to show anything.

**An entry that says "measure first" can be right about the method and wrong about the target.** This one was. Its structural reasoning -- one task, a blocking call stalls the others -- was correct and checkable, and the measurement it demanded is what found the real defect sitting beside the one it named. The value was in the instruction, not in the hypothesis.

## 2026-10-14 — The other half of the holes: 4.00 GiB of archive objects became 5.01 MiB

Earlier today's entry fixed the restore side of the base-image holes and filed the rest as `the-archived-base-object-still-carries-its-holes`, on the grounds that the archive object *is* the file and narrowing it is a format decision. Taken now. Measured on the same construction -- four shards, 6 401 keys, 200 commits of retained history, a `file://` store, a release build, four runs per arm with the first discarded:

| | before | after |
|---|---|---|
| base objects in the store | 4 294 975 488 B ( 4.00 GiB ) | 5 251 072 B ( 5.01 MiB ) |
| materialize base | 3.11 s | 0.24 s |
| assemble WAL | 0.25 s | 0.25 s |

**818x fewer bytes stored and transferred, and 12.9x off the stage that was 92% of a restore** -- on a local store, where there is no network latency to hide and the "transfer" is a page-cache read. A real object store has more to gain, not less.

### The decision the entry was parked on, and why it went the other way

The entry said the fix needed "a representation, a `SCHEMA_VERSION` bump ( currently 2 ), and a read path that still accepts every existing archive". The representation is a list of extents on `pb::ArchiveFile` plus a `sparse` flag; the version bump turned out to be exactly the wrong move, and the reason is already written in this tree.

`BaseManifest.checkpoint_time` carries the precedent verbatim: it is "deliberately NOT part of `history_anchor` -- adding a field to that hash would change the fingerprint of every existing history and break chain continuity at the sidecar's next reconnect." The same is true of the schema number itself, more strongly: `history::base_anchor` hashes `SCHEMA_VERSION` into the anchor, and every `validate_*` compares it with `!=` rather than a range. **Bumping it to 3 would refuse every archive in existence and invalidate every fingerprint derived from one** -- the precise opposite of "a read path that still accepts every existing archive".

So the extents are additive and uncommitted, and `size` and `crc32c` keep their meaning: the **file's** length and checksum, holes included. That is what makes the change safe rather than merely compatible. The anchor still commits to content; a restore still verifies the file it reconstructed, not the bytes it received; and an extent list that disagrees with the file it was derived from fails the CRC instead of quietly restoring something else. The encoding is canonical -- runs ascend, carry bytes, stay inside the file, and are separated by a real hole -- so adjacent runs are a writer bug and are refused rather than accepted.

**The one direction that does not hold is the old one.** A release from before this change, pointed at a base stored without its holes, refuses it on object length: "base object X is N bytes, manifest says M". A loud refusal, not a wrong restore, and the same outcome a schema bump would have produced at a hundredth of the cost. Written down in `docs/operations/backup.md` beside the version-2 paragraph, because it is the kind of thing an operator finds out during a recovery otherwise.

### What is left of the stage is the checksum over bytes that were never sent

The manifest's `crc32c` is the whole file's, so a restore has to hash holes it did not receive. Measured, `crc32c` over zeros runs at 16.0 GiB/s on this host: 250 ms for 4 GiB. Measured end to end, the stage after the change is **0.24 s**. The materialize stage is now, to within noise, *exactly* the cost of hashing the absent zeros, and nothing else.

That makes the next move obvious and also makes it not worth taking. A GF(2) shift of the CRC polynomial -- the `crc32_combine` trick -- would turn the stage from O( what the database appears to hold ) into O( what it holds ). It saves a quarter of a second off a one-off operation and has to be proved correct. The loop over a zero buffer stays, with the reasoning next to it, so a later session with a genuinely enormous apparent size knows what the lever is.

### The harness was checking the thing that changed

`inspect_archive` in `yesno-e2e` asserted `size != file.size` on every base object. It would have failed every archive scenario the moment the first sparse object was written -- which is the gate working, but it is also the measurement: the harness now reports `base_apparent_bytes` and `base_object_bytes`, and `archive.py` asserts the objects are under a sixty-fourth of the apparent length. Measured there, a two-shard database at 2 147 491 840 B apparent against 3 153 920 B stored: **681x**, so the threshold has two orders of magnitude of headroom and still fails the day someone ships the holes again. Shipping them is *correct*, which is exactly why only a scenario notices.

### Not taken

`SEEK_DATA`, again, and for the third time with the same reasoning: it would let the upload skip *reading* the holes as well, and it needs a `libc` call and the unsafe rules that come with it to save a scan whose cost is memory bandwidth on a one-off operation. The leader still reads its own gigabyte per shard; the store no longer stores it. If a leader's CPU during a base upload is ever shown to matter, that is the note to revisit.

## 2026-10-14 — A plan for external slab placement, and the consumer shape that asked for it

**Status: PROPOSED, nothing started.** A storage-format change behind a feature bit, in four
phases. Phase 0 needs no `yesno-core` change at all and pays regardless of the open question;
phases 2 and 3 bet on a number nobody has measured yet. Read the phase boundaries as decision
points, not as a schedule.

### What this is for

A consumer runs yesno as a genuine key-value store carrying **60 MiB and more per key**. Three
consequences follow immediately, and the first one is a correction to a result from the same week.

- **Their images are dense, so the sparse-object work of 2026-10-14 buys them nothing.** That
  change was 818x against *holes*. A database whose keys are 60 MiB has no holes worth skipping;
  its base is real bytes and its restore is bandwidth-bound. See
  `backup-archive-and-pitr.md`. The restore split measured there -- materialize base at 92% --
  holds for them for a completely different reason, and is not improved by that fix.
- **They are near the format's ceiling rather than comfortably inside it.** `ChunkRef.cell` is 40
  bits ( 1 TiB ), but `PageId` is `cell / 64` as a `u32`, which caps index-node addressing at
  256 GiB, and the documented working cap is 128 GiB per shard. At 60 MiB per key that is roughly
  **2 100 keys per shard**. Shard count is the only lever today.
- **A key is a small number of byte ranges.** At bitmap density a 60 MiB key is about 7 700 chunks
  of 8 KiB, allocated through the size-class ladder out of 2 MiB slabs: **about 30 slabs**, and
  consecutive ones when the key was ingested in one pass. Its index is roughly 20 bytes per chunk,
  so **the index is about 0.25% of the key's bytes**. That ratio is what makes everything below
  possible; without it there would be no small eager core to materialize.

### What the format is today

Stated so the plan can be checked against it rather than against memory.

- One file per shard, `shard-NNNN.yno`, holding one flat byte address space. `ChunkRef` is exactly
  8 bytes and every bit is contested: `[0:40) cell`, `[40:56) card_m1`, `[56:58) kind`,
  `[58:59) inline`, `[59:60) enc` and `[60:64) reserved`. The last five bits are **refused when
  non-zero**, deliberately, so a reader cannot mistake a future format for a valid file.
- Mapped read-only in `SEGMENT_SIZE` ( 1 GiB ) segments, one `Arc<MmapSegment>` each. **I6**:
  segments are never recreated, never unmapped while a `Buffer` may point into them, and the file
  never shrinks. Truncation under a live mapping is `SIGBUS`, which is not catchable as a `Result`.
- **I2**: the mapping is `PROT_READ` and every write is a `pwrite` on a separate descriptor, because
  containers hand out slices aliasing the mapping and writing through one of those is undefined
  behaviour rather than a torn read.
- Space is returned by `fallocate( PUNCH_HOLE | KEEP_SIZE )` per slab, never by truncating. The
  mechanism for turning a present region back into a hole therefore already exists.
- Allocation is by size class into `SLAB_SIZE` ( 2 MiB ) slabs. Each slab reserves a `SLAB_META`
  region holding its class, generation, used count and occupancy bitmap under a CRC. That region is
  explicitly **a cache of derivable state** -- `fsck::rebuild` recomputes all of it from the index --
  which is what makes it safe to write in place.
- `SuperBlock` carries `feat_required` and `feat_compat`. `feat::SUPPORTED` is **0**, and `decode`
  refuses any file whose `feat_required` names a bit this build does not implement. The mechanism is
  live and tested and nothing uses it yet, so the first real feature bit costs no new machinery.

### The decision: where the indirection goes

Three places could carry "this payload is not at that offset in this file".

**In `ChunkRef`.** Five spare bits exist. Rejected. The index dominates total size in the sparse
regime, which is why those bits were left reserved rather than spent; and per-chunk relocation is
more flexibility than the workload needs while costing more -- moving a chunk rewrites an index
entry, which shadow-pages its leaf and every node above it.

**In the segment.** 1 GiB granularity. Rejected: it is the mmap unit, and a 1 GiB fetch is not a
lazy fetch of a 60 MiB key.

**In the slab.** Taken. The slab is already the allocator's unit, already the unit `punch` operates
on, and already the unit `slabmeta` describes. Relocating a slab touches one placement record and
**no index entry at all**, because the cell arithmetic -- `slot_of_cell`, `trailer_offset`, the
ladder, `verify_once`, the extent trailers -- is untouched. The 40-bit cell stops being a file
offset and becomes a **virtual** address; a placement table says what backs each 2 MiB of it.

That is the whole idea. Everything below is consequence.

### Shape: the shard file becomes a cache over backing objects

A slab is in one of three states:

- **local** -- its bytes are at `cell` in `shard-NNNN.yno`, which is exactly today's behaviour and
  stays the default;
- **external, present** -- its bytes are *also* at `cell` in the file, materialized from a backing
  object;
- **external, absent** -- the range in the file is a hole, and a placement record says which object
  and offset hold it.

**Materializing is a `pwrite` into a hole, which is the exact inverse of `punch`.** That is what
keeps I2 and I6 intact: the mapping stays `PROT_READ`, the file never shrinks, no segment is
remapped, and the length was already final because `set_len` establishes it before anything is
written. Eviction is `punch` plus clearing presence, and it must respect `any_pinned_in` -- which is
reclamation condition 3, already implemented and already load-bearing.

**Presence must be derivable, not new durable state.** An absent slab reads as zeros, and zeros are
what a corrupt slab also looks like to `verify_once`. Rather than add an authoritative presence
bitmap -- which would have to be crash-safe and would make a half-materialized image
indistinguishable from a damaged one -- derive presence from the slab's own `SLAB_META`: write the
body first, fsync, then the 8 KiB meta. A partial fill leaves a meta that fails its CRC or
disagrees with the placement record's generation, and is simply re-fetched. Fetches are idempotent,
so a crash costs a re-fetch and nothing else. **Do not invert that write order**, and do not let a
reader consult `verify_once` before consulting presence.

**The placement table is the only new durable state, and it is authoritative.** Nothing can derive
which object backs slab *k*. One record per slab -- a `u16` object id into a small object-name table
plus a `u48` offset is 8 bytes -- so a 128 GiB shard costs 512 KiB. It is rooted in the superblock
beside the index root, shadow-paged and published by the same checkpoint, under **I4**: the
placement a checkpoint publishes must be the placement its index entries resolve against.

**The feature bit.** Define `feat::EXTERNAL_SLABS`, add it to `feat::SUPPORTED`, and set it in
`feat_required` **only when a shard actually has a non-local slab**. A fully local shard writes the
file it has always written, byte for byte, and an older binary opens it unchanged. One that does not
is refused at `decode` with the existing message rather than misread. This is the same shape as the
archive extents of 2026-10-14: additive, and inert when there is nothing to say.

**`yesno-core` cannot fetch.** The lean-core budget is five direct dependencies and no tokio, so the
fetch is a trait the server supplies -- synchronous, blocking, one range at a time -- and the server
implements it against its runtime. **This is a latency-contract change, not plumbing**: a query
touching an absent slab blocks inside the store on network latency. It must be opt-in per database
and it must be single-flighted per slab, or a hot cold-key is fetched once per concurrent reader.

### Phases

#### Phase 0 -- slab-granular, content-addressed archive objects. No core change.

Generalize `pb::ArchiveFile` so a file's `extents` may each name their own `object_key` and
`crc32c`, rather than all coming from one object. Cut a base file on `SLAB_SIZE` boundaries and key
each object by the content hash of its bytes.

This is a straight generalization of the sparse-extent work already shipped, it touches only
`yesno-server-utils`, and it buys three things immediately:

- **Base generations become incremental.** Consecutive checkpoints of a 60 GiB database share
  almost every slab, so generation *N+1* uploads only what changed and its manifest reuses *N*'s
  object keys. `gc.rs` already reclaims by reachability over retained manifests, so "keep an object
  any retained manifest names" is the rule it already implements.
- **A restore fetches ranges in parallel** at `ARCHIVE_FETCH_CONCURRENCY` instead of one stream per
  file, which is where a remote store's per-stream bandwidth cap currently binds.
- **A restore becomes resumable**, because an object either arrived whole and verified or did not.

**This is the phase that answers the consumer's original question**, and it answers it in a form
nobody proposed. "Incremental base retrieval" was refuted on 2026-10-14 as *laziness* on a database
holding a few hundred kilobytes. At 60 MiB per key the right reading of "incremental" is
**deduplication between generations**, and that one is correct.

#### Phase 1 -- the placement table, with everything still local.

Add the table, the feature bit, and the virtualization of `cell`, with every slab written as
`local`. Nothing changes observably; the table is written, read back, checked by `fsck`, and proved
inert. Ship it on its own so that the format change and the behaviour change are separately
bisectable.

Needs: a round-trip test at a non-trivial slab count, an `fsck` mode that validates placement
without fetching, and a sabotage test that a placement disagreeing with a slab's own meta is
reported rather than followed.

#### Phase 2 -- the fetch seam.

The `SlabSource` trait, single-flight, presence derivation, and the body-then-meta fill order.
Still no policy that makes anything external: the seam is exercised by a test source that serves
from a second local file.

#### Phase 3 -- the two policies, which are separate decisions.

- **Lazy materialization on restore and bootstrap**: bring up a follower on superblock, index,
  placement and WAL -- about 0.25% of the base -- and fetch payload slabs on touch or in the
  background. This is the one that bets on the working set.
- **Tiering**: let a cold slab live *only* in the object store. This is a different and larger
  decision, because it means the database directory is no longer the database. `du` stops being the
  answer to "how much data is this", a filesystem snapshot stops being a complete backup, and the
  retention of the external store becomes a durability dependency. **Do not let phase 3 merge the
  two.** Lazy materialization is a cache with a complete origin; tiering moves the origin.

### What has to be decided before phase 1

- **The per-shard cap.** At 60 MiB per key a 128 GiB shard holds about 2 100 keys. If that is the
  real deployment shape, `feat::LARGE_SHARD` and the `u32` `PageId` need a plan of their own, and it
  should be made before a second format change rather than after.
- **Whether the placement table is per shard or per database.** Per shard keeps it beside the
  superblock it is published with; per database would let a slab move between shards, which nothing
  needs today and which would break the shard-id guard.

### What has to be measured before phase 2

**The fraction of keys a follower touches in a window.** Lazy materialization turns a multi-minute
boot into seconds if the working set is small, and adds a network stall to every first read while
moving exactly the same bytes if it is not. This number is a property of the consumer's workload and
cannot be derived here.

Secondarily, and obtainable here: **the restore split at their shape** -- dense, 60 MiB keys -- to
confirm `materialize_base` is dominant for them and to size it in bytes per second rather than in
percentages. Generating that corpus needs a native ingest fixture driving the server, because
`flight_put` goes through monty and a scattered half-billion-ordinal key is not expressible there.

### Do not

- Do not spend `ChunkRef`'s reserved bits on this. They are refused-when-set on purpose, and the
  slab is the right granularity.
- Do not reach for `userfaultfd` or FUSE. The page fault is the wrong hook at this granularity, and
  this tree has declined `libc`-level filesystem calls three times for smaller gains.
- Do not land the placement table without the `fsck` path and the feature bit. Eight pieces of
  machinery in this codebase were built to spec and wired to nothing.
- Do not make a slab external and a slab absent the same concept. The first is a placement, the
  second is a cache state, and conflating them is what makes a half-materialized image
  indistinguishable from a corrupt one.

### Adoption: the client stages the bytes, the server takes ownership of them

A companion to the above, wanted by the same consumer shape and for the same reason. Writing a
60 MiB key through the ordinary path pushes those bytes over Flight, into the memtable, through the
WAL and then into the slab store -- several passes over data the client already has in hand.
**Adoption** lets the client put the object into an object store itself, hand the server a *key*
rather than the bytes, and have the server take the object over.

#### What is adopted, and why it can be a client's bytes at all

A staged object is **Roaring-serialized** or **raw bits**, at the client's choice, and the choice
is about the data rather than about convenience -- see the subsection below. What it is *not* is an
image in yesno's internal layout. A client that would have to reproduce the size-class ladder and
the extent trailers could not, and should not be asked to: `SuperBlock::decode` refuses a geometry
this build does not implement, so a client built against a different ladder would stage objects
the server rejects.

Roaring is a legitimate input rather than a lucky one because `roaring_format` round-trips `OrdSet`
and `tests/differential.rs` asserts **byte-level identity** with the `roaring` crate. That property
was built for importing `.roaring` files at `O( container count )`, and adoption is the same
import arriving from an object store instead of a path.

**The bytes are untrusted, and for Roaring the contract that makes that survivable already
exists.** `container::codec::decode` is a fuzz target by contract: for *any* input it returns
`Err` or a container satisfying its invariants, and never panics. Adoption is the first production
path where that contract faces genuinely adversarial input rather than a corrupted file, so it is
the reason to keep it rather than a new obligation. Raw bits need no such contract -- any 8 192
bytes is a valid bitmap -- which moves their whole risk into the framing the request declares.
Either way the staged object is consumed a chunk at a time: the point is not to hold 60 MiB, let
alone a larger key, in the server's heap.

#### Two staging encodings, because one of them is wrong for each half of the workload

**Roaring for sparse or mixed, raw bits for dense.** They are not interchangeable and the server
should accept both rather than making every client pay for the one that suits the other. A client
holding a thousand scattered ordinals must not be made to stage a mask; a client holding a dense
60 MiB key already *has* the bits and should not be made to serialize a container directory around
them, only for the server to take it apart again.

**Reuse the vocabulary that already exists.** The Flight surface names exactly this choice for
results -- `SetWire::Ordinals`, `Containers`, `Bitvector`, with an unknown choice refused rather
than silently answered as ordinals. Ingest should use the same names and the same refusal, so a
client that has already chosen a wire form for reads does not learn a second taxonomy for writes.
A sorted `u64` array is the obvious third form and `from_sorted_u32` is already there; it is not
proposed here only because nobody has asked for it.

**Raw bits have to be framed, and the framing belongs in the request.** A Roaring object is
self-describing; a naked bit array is not, so the base ordinal, the length and the word order have
to come from somewhere. Put them in the `adopt` message, not in a header on the object. A header
would make the staged object a new file format to version, fuzz and document, and it would destroy
the one property that makes raw bits worth having -- that a client can stage a memory-mapped
bitset **verbatim**, with no serialization step at all.

The framing is therefore pinned by the protocol rather than by the bytes:

- `base` is the first ordinal and **must be chunk-aligned** ( a multiple of 65 536 ), so a staged
  window is a whole number of chunks and chunk *i* is at byte offset `i * 8192`.
- The object's length must be **exactly** `chunks * 8192`. Not at least -- exactly; a trailing
  partial chunk is a framing error, not a short last container.
- Words are **little-endian `u64`**, bit *i* of word *w* being ordinal `base + 64 * w + i`. This is
  the in-memory bitmap container's own layout, which is what makes the copy a `memcpy`, and it is
  the same layout `unstable_arrow::bitmap_words` already lends to consumers. A big-endian host
  refuses rather than byte-swaps, as the superblock's endian field already does.
- The window is bounded by configuration. `Bitvector` refuses a result window above 16 384 chunks
  ( 128 MiB ) rather than clipping it, precisely because an unbounded sparse key could otherwise
  ask for a two-pebibyte mask; ingest needs the same bound for the same reason. A 60 MiB key is
  about 7 680 chunks, comfortably inside it.

**Raw bits are not "already in our format", and assuming they are is the trap.** They are the
*uncompressed input to kind selection*. A window staged as bits may well contain chunks that
should be stored as arrays or runs, and storing every one of them as a bitmap would make an
adopted key several times larger than the same data written through the ordinary path. So the
server runs the crate's own selection -- `ARRAY_MAX`, `BITMAP_DEMOTE`, `RUN_MAX_INTERVALS`, the
thresholds whose rationale `lib.rs` says not to touch -- and the wire form does **not** dictate the
stored kind. An all-zero chunk is dropped entirely rather than stored empty.

**Validation for raw bits costs one pass and no decode.** Any 8 192 bytes is a valid bitmap
container, so there is nothing to reject on structure; what the server must compute is the
popcount per chunk, which is what fills `card_m1` and what feeds the selection. That popcount runs
in the same pass as the CRC, so the whole validation of a 60 MiB object is one vectorized read.
Roaring is the opposite: cheap to lay out, but every container must go through
`container::codec::decode`, and the budget there is that it never panics on any input.

**Only Roaring can be adopted without a transform.** Phase C below keeps the client's object as
the payload, which needs a directory the payload carries -- Roaring has one. Raw bits can be blobbed
too, and more easily, since chunk *i* is simply at `i * 8192` and no directory is needed at all,
but it is admissible **only when the selection pass says every chunk in the window would have been
a bitmap anyway**. Otherwise blobbing raw bits is just the bloat above with a longer lifetime.

#### The ordering decision, which is the whole of the design

The scenario as posed is **commit first, materialize later**: the server accepts the key, the
create-or-update travels through the WAL, and the staged object is dropped once that operation
reaches the slab store. That ordering buys the lowest possible client latency and costs a property
the database currently has unconditionally.

**Between the commit and the materialization, the WAL names data that is not in the database.**
Every consequence follows from that one sentence:

- A crash in the window means recovery must re-read the staged object, so it has to outlive the
  *request* by as long as the WAL retains that record -- which is a retention question, not a
  request-scoped lease.
- An **archive restore** replays WAL from a base root. If a retained root predates the
  materialization, restoring through it needs the staged object too. So the staged object becomes
  reachable state that `gc.rs` has to account for, on the same footing as a WAL object.
- A reader between the two points either cannot see an acknowledged commit, or must fall through to
  the staged object -- which needs the external-placement read path and makes the staging store a
  **serving** dependency.

**Recommended instead: materialize, then commit.** Copy or transform the staged object into the
server-managed location first, verifying as it goes, and only then append the WAL record -- which
names the managed object, never the staged one. The client's `adopt` call blocks for the copy;
in exchange the database is self-contained at every instant, the staging lease is request-scoped,
`gc.rs` is untouched, and restore semantics do not change at all. When staging and managed prefixes
share a bucket and no re-layout is needed, that copy is a server-side `CopyObject` and no bytes
cross the server.

The copy is **not** free when the layout must change -- a Roaring container order is not a slab
order -- so tier one costs the server one read of the object. That is still far better than the
ordinary path, which costs several. **If the lower-latency ordering is wanted anyway**, the price
is explicit and should be paid deliberately: the staged object joins the reachability set, its
lease becomes server-renewable rather than client-held, and the archive's retention has to keep it
until every retained base already contains the materialized slabs. Do not take that ordering by
default, and do not take it before the reachability work is done.

#### The lock

The lease this needs has been written in this tree once already. `ArchiveWriterLease` plus
`lease.rs` is a conditional, compare-and-swap, TTL'd ownership record over an object store, and
`archive.rs` already drives `PutMode` and `UpdateVersion` for exactly that. Reuse the shape: a
lease object beside the staged object, owner id, expiry, CAS on every transition. It answers both
directions -- the client proves nobody else is writing the object it is about to hand over, and the
server proves the object did not change between validation and adoption.

**Constrain the key, do not trust it.** The client names a path *within* a server-configured
staging prefix, never a bucket, a URL or an absolute key, and the server reads it with its own
credentials. Without that rule the server is a confused deputy that fetches whatever it is told.
The tree already has the instinct in two places -- `download_base_file` refuses a manifest file
name that is not flat, and the e2e harness refuses a scenario path containing a separator -- and
this is the same check. Size is declared in the lease and bounded by configuration, because an
unbounded staged object is an unbounded server-side read.

#### Phases, and the first one needs no format change

- **Phase A -- ingest from an object key.** `adopt( key, staged_name, encoding, lease, content_hash )`:
  the server reads the staged object, validates it a chunk at a time -- decode for Roaring,
  popcount and kind selection for raw bits -- performs an ordinary bulk insert, commits, then
  releases the lease and deletes the staged object. No new format, no
  external placement, no change to recovery -- the bytes land exactly where an ordinary write would
  have put them. This alone removes the Flight hop and the client-side serialization round trip,
  and it is the honest first step because it can ship before any of the slab-placement phases.
- **Phase B -- adopt into managed objects.** Once phase 1 and 2 of the slab plan exist, the
  transform writes slab-formatted objects into the managed prefix and the WAL record carries their
  placement, so a large key is never resident in the server at all.
- **Phase C -- adopt without a transform.** Keep the client's Roaring object as the payload and
  reference it as a blob, which is what `ChunkRef`'s `enc` bit and `feat::ALT_ARRAY_ENC` were
  reserved for and what `per-key-blob-for-cold-keys` sketches. This makes adoption a pure
  server-side copy and unifies three filed items -- at the cost that entry already records: a
  blobbed key cannot carry per-chunk `card_m1`, so its `cardinality()` stops being free and becomes
  a payload read. Decide that deliberately; it is a headline property of the index.

#### Hazards worth naming now

- **Idempotency.** A retried `adopt` must not insert twice. The natural key is the content hash
  **and the declared framing**, not the hash alone: raw bits take their base and length from the
  request, so the same bytes staged at a different base are a different write and must not collide
  with the first. This is the same gap `no-idempotency-key-on-the-write-path` already records;
  solve them together rather than inventing a second mechanism here.
- **Orphans.** A staged object whose `adopt` never arrives is reclaimed by lease TTL, not left
  forever. `reap_stale_roots` is the precedent for sweeping abandoned staging state.
- **Partial adoption.** A transform that fails halfway must leave neither a partial key nor an
  orphaned managed object. The existing shape applies: write the managed objects, then the WAL
  record, then release -- so a failure before the WAL record leaves only unreferenced objects,
  which the same reclamation sweep removes.
- **Do not let `adopt` bypass the visibility rules.** It is a write like any other: it takes a
  version, it is ordered by the commit clock, and I9's non-decreasing commit time applies to it.
  An out-of-band ingest that skipped the commit clock would break wall-clock recovery targets for
  the whole database, not just for the adopted key.

### Self-review the same day, against the code rather than the prose

Three of the conclusions above are wrong and are corrected here; two numbers were stated more
firmly than they were derived; three constraints were missing. **Where this section and the text
above disagree, this section is the later word.** The central decision survives -- the slab is the
right indirection point and `ChunkRef`'s reserved bits should stay reserved -- and phase 0 comes
out stronger than it was argued, for a reason the plan failed to credit.

#### Corrected: presence cannot be derived from slab metadata while `fsck::rebuild` exists

The claim was "**the placement table is the only new durable state**", resting on deriving presence
from each slab's own `SLAB_META` under a body-then-meta write order. That does not survive the path
that makes `slabmeta` safe to write in place in the first place. **`fsck::rebuild` recomputes slab
metadata from the index** -- that is its whole purpose -- so run against a half-materialized image
it writes a valid meta for a slab whose body is absent. Presence then reads true, the bytes read
zero, and every chunk CRC in that slab fails.

So the no-new-state conclusion is **not established**. Either `rebuild` becomes placement-aware and
refuses to synthesize a meta for a slab the placement table calls absent, or presence gets an
explicit durable home of its own. The second option was dismissed above on the grounds that it
"would have to be crash-safe and would make a half-materialized image indistinguishable from a
damaged one"; the first option has to solve exactly that problem anyway, so the comparison was not
the one I drew. **Decide this before phase 2, not during it.**

#### Corrected: a fill breaks I2's letter rather than preserving it

The claim was that materializing a slab "keeps I2 and I6 intact" because it is a `pwrite` into a
hole. I6 is fine -- nothing shrinks and no segment is remapped. **I2 is not.** Its text is
"mapped pages are read-only and immutable once published", and the discipline behind it is
write-then-publish: a checkpoint writes into free space and publishes an index pointing at it
afterwards, so no reader can reference bytes still being written. A fill inverts that order. The
index entry is **already published** and the bytes arrive later.

The rule has to be restated as **immutable once *present***, with the presence flip as the
publication point for the bytes. That covers readers arriving through a `ChunkRef`. It does not
cover paths that read **by offset rather than by reference**, and the plan named only one of them:

- `fsck`, which the plan does mention;
- **`verify_once`'s backward invalidation scan**, bounded by `MAX_VERIFIED_SPAN`, which the plan
  does not. It reaches below a write to find cached entries that overlap it, and that reach can
  cross into an absent slab.

The mirror-image guard already exists and should have been cited: `punch` is gated on
`any_pinned_in`, which is reclamation condition 3. A fill needs its counterpart. And because I2
lives in a `//!` block in `segment.rs`, amending it is **part of this work** rather than follow-up,
by the rule that a stale rationale comment is worse than none.

#### Corrected: a 32-bit CRC cannot be a content address

Phase 0 says to key each slab object "by the content hash of its bytes" while proposing to reuse a
manifest field named `crc32c`. Taken literally that is a silent-corruption bug. **Thirty-two bits
collide by birthday at about 65 536 objects**; a 60 GiB database is roughly 30 000 slabs and a
retention window holds several generations of them, so a collision is reachable in ordinary
operation -- and its consequence is serving the wrong slab, not an error. The address must be the
**SHA-256** `history.rs` already computes for every fingerprint in this format. A per-range
`crc32c` may stay beside it as the transport check it already is; it is not a name.

#### Corrected: `gc.rs` would leak every slab object, and that is the safe failure

`classify` requires `db/<uuid>/term/<term>/{base|wal}/...`. A content-addressed prefix outside the
term tree falls to `Kind::Unrecognized`, which is **kept and reported** rather than deleted, so
phase 0 as written reclaims nothing at all until `classify` learns the shape. Mandatory work, and
the failure direction is the right one.

**The dedup claim itself checks out.** `Kind::BaseFile` is deleted on `!keep_files.contains( key )`,
and `keep_files` is the union of every retained manifest's object keys -- so an object two
manifests name survives the pruning of either. No change needed there.

**One thing to record rather than assume**: a content address is deliberately **term-independent**,
while every key shape in this archive is term-scoped on purpose, so that a promoted timeline cannot
overwrite an older timeline's identically numbered objects. Identical bytes make sharing across
terms safe, but that is a reasoned exception to a stated invariant and has to be written down where
the invariant is.

#### Added: what dedup is actually keyed on, and the allocator policy that makes it work

Unstated above: dedup granularity is **byte-identity of a whole 2 MiB slab**, not "payloads
unchanged". A slab with a single newly allocated slot is a new object, because its occupancy bitmap
and trailer table moved.

What rescues the hit rate is a policy the plan did not credit. `Slab::new( class, generation )`
stamps the generation at **creation**, and `begin_generation()` only advances the allocator's
counter -- so an untouched slab's metadata does not churn from checkpoint to checkpoint. And
`alloc.rs` already keeps one checkpoint's allocations in a **contiguous slab run**, which there is a
test named for. Together those are what make slab-level dedup effective rather than theoretical,
and they are support for phase 0 rather than a caveat against it.

#### Derived: two numbers that were guesses

**The index ratio.** "Roughly 20 bytes per chunk, so about 0.25%" was not derived.
`CHUNKKEY_BYTES` is 14 and `ChunkRef` is 8, so an untruncated entry is 22 bytes -- but index leaves
store **truncated** big-endian suffixes, and across one key's consecutive chunks nearly the whole
`ChunkKey` is shared, so 10 to 12 bytes is likelier. The honest figure is a range,
**0.15% to 0.28%**, and every conclusion that rests on it holds across the whole range. The guess
landing inside the range was luck.

**Superblock headroom** was assumed. Checked: the fields end at offset 192 and the CRC sits at
`PAGE - 4`, so about 3.9 KiB of the page is free. A placement root fits comfortably.

#### Gaps now named

- **Slab granularity is right conditional on this workload**, and the plan presents it as right
  outright. A key with mixed container kinds spreads over several class-specific slab runs, and
  packed pages put small payloads in a shared class -- so a 2 MiB fetch can serve an 8 KiB need and
  drag in other keys' payloads, up to **256x read amplification**. Harmless for dense 60 MiB keys,
  bad for a sparse workload. This is a second and independent reason phase 3 must be opt-in per
  database; the plan argues that only from latency.
- **The fetch must not happen while holding a store lock**, which is the constraint that actually
  decides where the seam can sit. `verify_once` takes a per-shard mutex and the node reader takes a
  mutex plus an rwlock read; a blocking object-store call inside either stalls every reader of that
  shard. "A latency-contract change" understates it.
- **"The WAL record carries the placement" is unverified.** Nothing was checked about whether WAL
  record types are extensible or what replay would do with such a record. Read it as an assumption
  to test before phase B, not as a decision.
- Minor: phase A "removes the client-side serialization round trip" is true for raw bits and false
  for Roaring, which still has to be serialized by the client.

#### The content address: SHA-256, and why the choice is not a cryptographic one

Settled after asking whether BLAKE3 should be preferred. **It should not, for phase 0, and the
reason is not that SHA-256 is stronger.**

**Collision resistance does not separate them.** Both target **128-bit** collision resistance.
SHA-256 reaches it as the birthday bound on a 256-bit output; BLAKE3's security target is 128 bits
and **does not rise with output length**, so asking its extendable output for 512 bits buys nothing
against collisions. On the number they are identical and both are far past anything reachable.

What differs is confidence in that number, and there SHA-256 is the conservative pick: **64 rounds
with published collision work reaching roughly half of them, under continuous attack since 2001**,
against BLAKE3's **7 rounds** -- trimmed from BLAKE2s's 10 deliberately for throughput, which is the
design's principal criticism -- and five years of history on that particular parameterisation.
BLAKE3 inherits real pedigree through BLAKE2 and BLAKE, so this is a margin argument, not a doubt
about soundness. Any specific best-attack round count should be re-checked rather than quoted from
here.

**And the threat model makes the comparison moot.** Replacing an existing victim slab is a
**second preimage**, about 2^256 for both. The only 2^128 route is a chosen-prefix collision, which
needs the attacker to influence the victim's bytes as well as their own. Both resist. So the
content address is not where this design's security is decided.

**It is decided by scoping, which is a separate decision and has to be made.** A content-addressed
namespace shared across tenants means one tenant's upload can be served out of another tenant's
object, whichever hash is used -- that is what dedup *is*. Scope the address space **per database**
unless cross-tenant dedup is explicitly wanted, and note that choosing otherwise pre-decides part of
`tenant-and-identity-namespace-model`, which is still open.

So the tiebreakers are the ones that actually separate the two. `yesno-server-utils` already
depends on `sha2`, and every commitment in this archive format -- base anchors, per-shard WAL chain
fingerprints, the `FINGERPRINT_DOMAIN` prefix -- is already SHA-256. **`blake3` is absent from the
workspace entirely, not even transitively.** Reusing the hash the format already commits with beats
adding a second family for a speed difference that does not bind: a base capture to an object store
is network-bound, and SHA-256 with hardware extensions already outruns the upload. The three
recorded `SEEK_DATA` refusals are the same reasoning about the same one-off operation.

**Two warnings that follow.**

- **Do not truncate the address.** A 128-bit object name is 64-bit collision resistance, which *is*
  adversarially reachable. If key length becomes a problem, shorten the prefix structure around the
  address, never the address.
- **Build it the way `history.rs` already builds fingerprints.** SHA-256 is Merkle-Damgård and
  length-extendable; `field()` writes an eight-byte length before every variable-length value, which
  is exactly the mitigation. A content address over anything but a fixed-length byte range inherits
  that obligation.

#### If BLAKE3 is ever adopted, it is for the Merkle property and not for speed

BLAKE3's distinctive feature is that it is internally a Merkle tree, so it supports **verified
subrange reads**. That is precisely what a lazy fetch wants -- and the plan above designs it away by
cutting objects at slab granularity, so every object is 2 MiB and is verified whole.

The condition under which it stops being a preference and becomes the mechanism: **one object per
shard file, BLAKE3-addressed, with verified range reads**, instead of tens of thousands of slab
objects per generation. That trades dedup away for object count, and the count is not trivial --
60 GiB at 2 MiB is about **30 700 objects for the first generation**, and `gc.rs`'s `survey` lists
every key under the database prefix *and* decodes every manifest it finds, so the reclamation sweep
grows with it. If that sweep becomes the bottleneck, this is the alternative, and BLAKE3 is what
makes it possible. Do not reach for it before then.

## 2026-10-14 — Verdict on the slab plan: go on phase 0 and phase A, and the per-shard cap is promoted to a blocker

**Decision recorded, not new analysis.** The plan and its self-review are the two entries above;
this is the go / no-go over them, plus the one piece of it that was checked against the code
afterwards and came back more serious than the plan presented it.

### The verdict

**Go: phase 0** -- slab-granular, content-addressed archive objects. It touches only
`yesno-server-utils`, needs no `yesno-core` change, no feature bit, no format-version bump and no
invariant restated. It pays on its own ( incremental base generations, parallel range fetch,
resumable restore ) and, decisively, **it does not depend on the number nobody has measured**. The
dedup it buys is a property of how checkpoints write slabs, and the self-review confirmed the two
policies that make the hit rate real: `Slab::new( class, generation )` stamps the generation at
creation, and `alloc.rs` keeps one checkpoint's allocations in a contiguous slab run. If the rest
of the plan is never built, phase 0 is still correct work.

Three things are **mandatory inside phase 0**, not follow-ups: the address is SHA-256 and
untruncated; `gc.rs::classify` learns the new key shape before any such object exists, or the
archive leaks silently; the address space is scoped per database unless cross-tenant dedup is
explicitly wanted.

**Go: phase A** -- `adopt` from an object key, landing through an ordinary bulk insert. Also no
format change, also shippable alone, and it removes the Flight hop, which is the consumer's actual
complaint. Take **materialize-then-commit**. The commit-first ordering the scenario was posed with
is buildable, but it prices in reachability work in `gc.rs`, a server-renewable lease, and a
staging store that becomes a *serving* dependency; do not pay that before the cheap ordering has
been measured as insufficient. Idempotency is a precondition rather than a hazard, and it is the
same gap `no-idempotency-key-on-the-write-path` already records.

**No-go: phases 1, 2, 3, B and C.** Not rejected -- unready, and each for a stated reason. Phase 3
rests on the fraction of keys a follower touches in a window, which is a property of the consumer's
workload and cannot be derived here. Phase 2 carries an open correctness question the self-review
opened and did not close: presence cannot be derived from `slabmeta` while `fsck::rebuild` exists.
Phase B rests on "the WAL record carries the placement", which is an untested assumption about WAL
record extensibility.

### The per-shard cap, checked against the code

The plan listed this under "what has to be decided before phase 1". That placement was too mild.
Checked today:

- `PageId` is `u32` ( `index/tree.rs` ) and `PAGE_ID_SHIFT` is 64 ( `db/store.rs` ), so index-node
  addressing tops out at **256 GiB** of shard address space.
- **The cap binds on index-node placement, not on payload.** `ChunkRef.cell` is 40 bits, 1 TiB, and
  payload never goes through `PageId`. The sole conversion is `cell_to_page_id`, reached from
  exactly one caller, `ShardStore::append_node`.
- **There is exactly one enforcement site in the tree**: the `u32::try_from` in `cell_to_page_id`,
  which yields `CodecError::Invariant( "index page id exceeds 32 bits" )`. The failure direction is
  right -- an error, not a wrap, not corruption. What is wrong is *when* and *how predictably* it
  arrives. It surfaces out of a checkpoint, after the data has been accepted, and it fires when an
  index node happens to be allocated above the line rather than when the shard crosses a threshold.
  Because the index class's slabs are interleaved with payload slabs in allocation order, the
  crossing point is a function of allocation history, not of size. A database can sit above the
  line for some time and then fail to checkpoint.
- **128 GiB is a comment, not a check.** It appears in `extent.rs` and `db/store.rs` as the "cap"
  the 40-bit cell and the 32-bit page id are sized comfortably past. Nothing enforces it, and
  `docs/operations/index.md`'s operating envelope states **no capacity limit at all** -- so an
  operator has no way to learn the number before meeting it.
- `feat::LARGE_SHARD` is declared in `superblock.rs` and unimplemented; `feat::SUPPORTED` is 0.

At 60 MiB per key that is roughly **2 100 keys per shard** at the documented 128 GiB and about
**4 400** at the hard 256 GiB. Shard count is the only lever today.

### What follows, in order

1. **Make the cap explicit and early, and document it.** A refusal at open or at allocation with a
   number in it, plus a line in the operating envelope. This is cheap, independent of every phase
   above, and valuable whether or not external placement is ever built -- the present behaviour is
   an undocumented limit that announces itself as a failed checkpoint.
2. **Ask the consumer the shape question**: keys per shard and shards per database at their target
   size. The answer decides whether `LARGE_SHARD` is urgent or theoretical.
3. **Only then decide `LARGE_SHARD`.** If the deployment shape really is 60 MiB keys at volume, a
   plan for the 32-bit `PageId` belongs *before* a second format change lands on top of the current
   geometry, not after. This reorders the plan: the cap is now a blocker on phase 1 rather than a
   question to settle alongside it.

Item 1 does not wait on items 2 and 3, and should not be bundled with them.

## 2026-10-15 — The consumer's shape arrives: LARGE_SHARD is not needed, and phase 0 inherits a 16-44 MB manifest

The two numbers the verdict entry asked for came back. **Item 3 of that entry closes rather than
proceeds**, and item 1's cap work turns out to have been the right thing to build first for a
reason the entry did not anticipate: the cap is not binding, so what the consumer needed from it
was the *number*, not the refusal.

### What was asked and what came back

- **Total data per database: 500 GiB.**
- **Size distribution: 70% of values within 100 MiB, 20% within 250 MiB, 8% within 500 MiB.** The
  remaining 2% was not stated, and that gap is the only input that could still move the answer.

Note that this revises the working figure. The plan above was written against "60 MiB and more per
key"; the real distribution is heavier, with a mean around 115 MiB, so every per-key number in
those entries reads low by roughly 2x. The conclusions do not change sign.

### The derivation, so it can be re-derived rather than re-measured

Bands treated as uniform within each, the unstated 2% priced twice -- once with the tail running to
1 GiB, once to 4 GiB:

| tail to | mean key | sd | keys at 500 GiB |
| --- | --- | --- | --- |
| 1 GiB | 115 MiB | 139 MiB | ~4 443 |
| 4 GiB | 146 MiB | 355 MiB | ~3 508 |

**This database is three to four thousand keys.** Worth stating plainly, because it changes which
risk matters: at this object count the threat to a shard is routing variance, not volume.

Per-shard load is then the live share, plus three standard deviations of routing imbalance over
`keys / shards` draws, times 1.47 for space amplification, against the 256 GiB cap ( tail at
1 GiB ):

| shards | live/shard | +3 sigma | amplified | fraction of cap |
| --- | --- | --- | --- | --- |
| 4 | 125.0 GiB | 138.6 | 203.7 | 80% |
| 8 | 62.5 | 72.1 | 106.0 | 41% |
| 16 | 31.2 | 38.0 | 55.9 | 22% |
| 32 | 15.6 | 20.4 | 30.0 | 12% |

A 4 GiB tail costs about seven points of utilization at every shard count and changes no decision.

### The recommendation: 16 shards

Eight fits 500 GiB and is the configured default. **Sixteen is the advice**, because the shard
count is creation-only and 500 GiB is a target rather than a ceiling -- 16 absorbs roughly a
doubling before the cap is a conversation again. Four is refused: 80% of an unraisable cap on day
one, before the tail is known.

**`feat::LARGE_SHARD` is therefore not needed and should not be designed.** It stays declared and
unimplemented. This removes the blocker the verdict entry placed in front of phase 1 -- the
geometry question is settled by configuration rather than by a format change.

### Three caveats the numbers above rest on

- **The 1.47x amplification is measured, but not on this shape.** It is the consumer plateau
  recorded under `the-fresh-process-half-of-punching-is-unverified`: 26.82 MB steady against an
  18.24 MB fresh store. Small corpus, and *physical blocks* rather than address space. It is used
  here because it is the only empirical anchor in the tree. The mechanism does transfer: `alloc`
  never scavenges partially free slabs from older generations, so address space returns only when
  a slab empties completely and is punched.
- **That figure is conditional on compacting out of process.** The inherited-slab confinement
  refuses reuse in a process that has already opened the directory, so a server that compacts
  **in band sees none of the gain** and should budget worse than 1.47x. Same caveat as the one
  already recorded for `haiiie`.
- **The unstated 2% is the only live unknown.** It would have to reach tens of GiB per key to
  threaten 16 shards.

### Phase 0 inherits an object count and a manifest size nobody priced

500 GiB at `SLAB_SIZE` is **256 000 slabs per base generation**. Phase 0 cuts one content-addressed
object per slab, so a base manifest carries a quarter-million `FileExtent` records instead of a
handful. Sizing it two ways, at protobuf field overhead:

- extent carrying only the 32-byte SHA-256, the object key derived from it: ~64 B per extent,
  **~16 MB** per manifest;
- extent carrying the key as a hex path string as well: ~172 B, **~44 MB**.

Today's manifest is kilobytes. **This does not sink phase 0**, and the dedup argument is untouched
-- consecutive generations still share nearly every object. What changes is that the manifest stops
being a small message:

- store the address, derive the key, and never write both. The 2.7x between the two rows above is
  entirely a redundant string.
- `gc.rs::survey` **decodes every manifest it finds**, so a retention window holding several
  generations decodes that size per generation per pass. The reclamation pass becomes the place
  this cost lands, exactly as the BLAKE3 note predicted at a fifth of the scale.
- a restore downloads and parses it before fetching a byte.

**And this strengthens the alternative that note named.** One object per shard file with verified
subrange reads -- which is what BLAKE3's internal Merkle tree buys and SHA-256 does not -- trades
dedup for an object count four orders of magnitude lower. At 30 700 objects it was a contingency.
At 256 000 per generation it deserves to be priced against phase 0 before phase 0 starts, rather
than kept as the thing to reach for if the sweep becomes the bottleneck.

That comparison is the one piece of new work these numbers create. It does not block phase 0; it
decides what phase 0 should be.

## 2026-10-15 — Measured: the object count is not what phase 0 should fear, and one-object-per-shard loses at every churn rate

I said yesterday that at 256 000 objects per generation, the one-object-per-shard-file alternative
"deserves to be priced against phase 0 before phase 0 starts". **It was priced, and it loses.** The
correction is mine: I weighed phase 0's object count without weighing what its dedup saves, and the
two are not close.

Measured with a scratch crate under `.agents-workspace/tmp/manifest-scale`, prost 0.14 against the
real message shapes, release profile, Rust 1.98. 500 GiB over 16 shards is 256 000 slabs, 16 000
per shard file.

### The manifest, and the 3.1x that is pure redundancy

| extent encoding | manifest | per extent | decode |
| --- | --- | --- | --- |
| address only, object key derived from it | **13.04 MB** | 51 B | 20.1 ms |
| address plus the key spelled out beside it | **40.94 MB** | 160 B | 38.1 ms |

My estimates of 16 MB and 44 MB were high by about 20%; the shape of the conclusion stands and the
numbers are now measured rather than counted on fingers. **Store the address and derive the key.**
The 3.1x is a 64-character hex string written next to the 32 bytes it is made of, and it costs
28 MB per manifest and 18 ms per decode to carry it twice.

### The object count costs far less than it looks, because dedup is the point

**Pricing the listing as generations times slabs is the error that makes phase 0 look
prohibitive**, and it is the one I made. Generation N+1 adds only the slabs that changed, so after
`g` generations at churn `c` the archive holds `SLABS * ( 1 + ( g - 1 ) * c )` objects. What
`gc.rs::survey` holds in its `Vec<String>`, at 8 retained generations:

| churn | keys | String heap | list to `Vec` | keep-set |
| --- | --- | --- | --- | --- |
| 2% | 291 840 | 53.7 MB | 251 ms | 24 ms |
| 5% | 345 600 | 63.6 MB | 304 ms | 30 ms |
| 20% | 614 400 | 113.0 MB | 526 ms | 61 ms |
| 100% | 2 048 000 | 376.8 MB | 1.76 s | 288 ms |

At any plausible churn this is tens of megabytes of transient memory and a third of a second of CPU
on a pass whose default interval is an hour. **It is not the bottleneck and should not have been
treated as one.**

### What dedup is worth, which is the term I left out

Per base generation, against the alternative of one content-addressed object per whole shard file:

| churn | slab-granular | one object per shard | ratio |
| --- | --- | --- | --- |
| 2% | 10.0 GiB | 500.0 GiB | 50x |
| 5% | 25.0 GiB | 500.0 GiB | 20x |
| 20% | 100.0 GiB | 500.0 GiB | 5x |
| 100% | 500.0 GiB | 500.0 GiB | 1x |

**The alternative never wins.** Content addressing at whole-file granularity means any change to a
shard is a new object and a full re-upload, so it pays 500 GiB per generation at every churn rate
and converges to parity only where dedup has nothing left to find. Trading 475 GiB of upload per
generation for 64 MB of transient memory is not a trade.

**So the BLAKE3 note above is refuted at this scale rather than strengthened**, and the condition
it set out -- "if that sweep becomes the bottleneck" -- is measured and not met. Verified subrange
reads remain the right mechanism for a *lazy fetch* under phase 3; they are not a reason to coarsen
phase 0's granularity. SHA-256 stays the content address.

### What the pass does cost, which is network rather than CPU

Two terms the model above makes visible, neither of which changes the verdict:

- **`survey` downloads and decodes one manifest per retained base.** Eight generations at 13.04 MB
  is 104 MB per reclamation pass, hourly by default. Worth knowing before someone sets
  `--retention-interval-secs` low.
- **The listing is the round trips, not the bytes.** `list_relative` over the whole database prefix
  at 1 000 keys per page is ~346 requests at 5% churn. At a typical per-request latency that is
  seconds to tens of seconds of wall clock, and it dwarfs the 304 ms of local work. If a pass ever
  needs to be cheaper, that is the term to attack -- not the manifest, and not the object count.

### Limits of this measurement

Synthetic 32-byte addresses rather than real hashes, which is sound because size and parse cost do
not depend on the bytes. No network and no object store: every figure above is local encode, decode
and allocation. The round-trip estimate is arithmetic over a page size, not a measurement. Decode
times are one host, release profile, and are reported to show an order of magnitude rather than to
be compared against a budget.

## 2026-10-15 — Phase 0 lands: a base file is now content-addressed slabs, and three bugs were the same omission

The first phase of the external-slab plan, which the verdict entry marked go and the measurement
entry settled the shape of. **No `yesno-core` change, no feature bit, no schema-version bump.**

### What changed

`FileExtent` gained `content_hash` ( SHA-256, whole, never truncated ) and a per-object `crc32c`.
A base file is now one of two shapes and never both:

- `ArchiveFile.object_key` names one object and the extents are runs inside it -- every archive
  written before this, unchanged;
- `object_key` is empty and **every extent names its own object** at `db/<uuid>/slabs/<address>`.

`SCHEMA_VERSION` stays at 2 for the reason the sparse work established: added fields, not changed
meanings, so every archive already in a store still restores. The direction that does not hold is
an older release reading a base this one writes, and it fails to find an object rather than
reconstructing from the wrong bytes.

**The cut is `yesno_core::store::SLAB_SIZE`, imported rather than restated.** That alignment is the
whole reason dedup works: a checkpoint dirties the slabs it touched and leaves the rest
byte-identical, so generation `N+1` renames almost every object `N` already stored. Cut anywhere
else and an unrelated write shifts every later object. The cost is that hole detection coarsens
from `SPARSE_WINDOW` to the slab, because an object cannot be half present -- a one-megabyte hole
inside a two-megabyte slab is now stored. `archive.py`'s 64x assertion still passes, so the sparse
saving survives the coarsening.

Uploads run 16-wide and each checks `head` before `put`, so **a slab unchanged since the last
generation is not sent**. That is the 20x of the measurement entry, obtained without threading the
previous manifest anywhere.

### Two decisions inside the change

**`validate_extents` had to stop refusing adjacent extents.** Under one object per file, touching
runs meant the writer failed to merge them and the list was not canonical. Under one object per
slab, two consecutive slabs that both carry data are touching runs and are the ordinary case. The
rule is now per shape: adjacency is a defect in the first and expected in the second, and only
overlap is refused in both. This is the kind of invariant that looks like it transfers and does
not.

**The restore fetches with `buffered`, not `buffer_unordered`.** The file's CRC32C covers the holes
as well as the runs, so it has to accumulate from offset zero upward; out-of-order completion would
mean either holding the whole file or composing CRCs. Ordered concurrency costs nothing here and
keeps the verification sequential. Each object is checked by length, then by its own CRC, then the
reassembled file against the manifest's whole-file CRC -- the last being the one that proves the
*file*, since the first two only prove each object is what its own extent described.

### `gc.rs` was mandatory, and the self-review was right about why

`classify` requires `db/<uuid>/term/<term>/...`, so without a change every slab object would have
fallen to `Kind::Unrecognized` -- **kept and reported**, never deleted. The archive would have
grown without bound while every other signal looked healthy. `Kind::Slab` is now matched on a
64-character hex name under `db/<uuid>/slabs/` and reclaimed purely by reachability.

**It is deliberately not term-scoped**, which is a reasoned exception to a stated invariant and is
written down where the invariant is. Every other key here carries a term so a promoted timeline
cannot overwrite an older one's identically numbered object; two writers that produce a content
address produced the same bytes, so there is nothing to fence, and scoping it by term would defeat
the sharing between generations it exists for.

One thing the fix surfaced: `keep_slabs` has to be an owned `BTreeSet<String>` where `keep_files`
borrows, because a slab key is *derived* rather than spelled out in the manifest. And `plan` must
hex-encode the UUID **without** `uuid_hex`'s length check -- it is a planner, not a validator, and
refusing there would turn a bad identity into a failed reclamation pass rather than a rejected
manifest. A prefix matching no key keeps objects, which is the safe direction.

### Three bugs, one omission: the file that is entirely zero

It broke validation, then the e2e harness, then restore, and each time I fixed the symptom before
seeing the cause. **A file with no bytes at all has no extents, so it names neither an object nor
an address -- and needs neither.** The shape check read that as "neither", the harness joined an
empty key onto the object directory and measured the directory, and the restore asked the store for
an object at the empty path.

The fix that generalizes, rather than the three that did not: **the restore dispatches on
`object_key.is_empty()`, not on whether any extent is addressed.** A file whose bytes are elsewhere
and a file whose bytes are nowhere are the same reassembly with a different number of fetches, so
they take one path -- `set_len`, fetch nothing, hash the holes, verify. The empty case stopped
being special.

Worth recording as a pattern: all three failures were a *degenerate* input to a new encoding, and
the encoding's own tests did not have one until the harness supplied it. `archive.py` found two of
the three, which is the argument for running it before claiming the change works.

### `base_anchor` now commits to less, on purpose

It hashes `file.object_key`, which is empty for a slab-addressed file, so the anchor commits to
what each file *is* -- name, length, CRC32C -- and no longer to where its bytes were put. That is
the right division: the locations of a content-addressed file's objects are a function of its
content, so hashing them would commit to the same information twice. Per-extent addresses stay
outside the hash for the reason `checkpoint_time` gives. Noted in `history.rs` beside the function.

### Gates and what is not done

`scripts/gate.sh` passed. `gate-pg.sh` was run as well -- not because `yesno-server-utils` has a
Bazel target, it has none, but because this change touches `yesno-e2e`, whose image that gate
builds. `archive.py`, `archive_seed.py`, `pitr.py`, `pitr_retention.py` and `basebackup.py` all
pass.

Not in this increment, and both are the same follow-up: the `head` round trip per slab is how an
unchanged object is skipped, and the previous generation's manifest would answer that for free --
256 000 head requests per capture at the consumer's scale is the term to remove next. The manifest
itself is still written whole per generation.

## 2026-10-15 — The skip set: a capture now costs the churn, with no round trip for what did not change

Phase 0's follow-up, and the term the previous entry named as the only thing the 20x bandwidth
saving still cost. Increment 1 skipped an unchanged slab by asking the store whether the object was
there -- correct, and 256 000 `head` requests per capture at the consumer's scale.

**The previous generation's manifest answers the same question for free.** `slabs_of_active_base`
reads `state.pb`, follows `latest_base_manifest`, and collects the content addresses it names. A
slab in that set is skipped outright: no upload, and no request of any kind. At 500 GiB and 5%
churn that is 256 000 requests becoming about 12 800, and those remaining ones still `head` before
putting, which is what makes a *resumed* capture cheap -- an interrupted run's objects are found
rather than sent twice.

### Why the set can be trusted, which is the whole of the correctness argument

Reclamation keeps every object named by a retained manifest, and **the active base is never
deletable** -- `the_active_base_is_never_deleted` is the test. The active base is exactly what
`state.pb` points at. So every object this set names is in the store.

The part worth stating plainly: **this adds no failure mode a restore does not already have.** If
the active base's objects could vanish, restoring from it was already broken, and the skip is
trusting precisely what the restore path trusts. That is the argument that makes skipping the
`head` safe rather than merely cheap.

### Every failure returns the empty set, and one of them was mine

No `state.pb`, no active base, a state that will not load, a manifest that will not decode, a
manifest written before slab objects existed -- each yields an empty set. An empty set costs a
`head` per slab and is **always correct**, so every one of those degrades to increment 1's
behaviour rather than skipping an upload that was needed. The asymmetry is the design: a set that
is too small wastes a round trip, a set that is too large loses data.

I wrote `self.load_state().await?` first, which propagated. `load_state` validates the schema
version, so a `state.pb` this build could not read would have **failed the entire base capture** --
and in the same function whose doc comment promised to degrade. The test caught it. It now
degrades, and the reasoning is recorded beside it: `put_base` publishes `state.pb` immediately
afterwards, so a bad state is still reported, by the code whose job that is rather than by an
optimisation that happened to read it first.

### The test is about the assumption, not the code

`a_slab_the_active_base_already_holds_is_never_sent` runs against an **empty** store with a
populated skip set. Increment 1's behaviour -- `head`, miss, upload -- would have written every
object; this writes nothing and still produces a complete manifest, because a skipped upload must
never mean a skipped extent. It passes only because the set is taken on trust, which is exactly
what makes it worth having as a test: it will fail the day someone makes the skip conditional on
something the store says.

`gate.sh` passed. `gate-pg.sh` was not run and does not apply: this touches `yesno-server-utils`
alone, which has no Bazel target, and unlike the previous increment it does not reach `yesno-e2e`.
`archive.py`, `archive_seed.py` and `pitr_retention.py` pass.

### What is left of phase 0

The manifest is still written whole per generation -- 13 MB at 500 GiB, measured -- and `survey`
downloads one per retained base on every reclamation pass. That is now the largest remaining
per-capture and per-pass cost in this path, and the listing round trips behind it are larger still.
Neither blocks anything; both are recorded under the measurement entry above.

## 2026-10-15 — A capture and a reclamation pass could not safely overlap, and phase 0 is what made that true

Found by asking what phase 0 changed about reclamation rather than about bandwidth. The answer is
a hazard that did not exist a day ago, and it is the kind that produces a published base nobody
can restore.

### The mechanism

`put_base` uploads every slab object and publishes the manifest **last**, so while a capture runs
its objects are named by no published manifest. `gc::plan` is reachability over the manifests the
survey found. A pass that overlaps a capture therefore plans to delete exactly the objects that
capture is about to reference -- and the plan is *right* about every manifest it can see.

**This was not reachable while a base file was one object per generation.** Each generation wrote
under its own `base/<gen>/` prefix, so a capture depended on nothing but its own uploads, and an
interrupted one left orphans the next pass was supposed to collect. Content-addressed slabs made a
capture depend on objects an **older generation owns**: an unchanged slab is proven present with a
`head` and then named without being re-sent. Drop the base that first stored it and the manifest
published seconds later is a dangling reference.

The two skip paths are not equally exposed, and the difference is worth stating because it is the
whole of the argument:

- **The increment-2 skip set is safe on its own terms.** It is built from the *active* base, and
  the active base is never deletable -- `the_active_base_is_never_deleted`.
- **The increment-1 `head` is not.** It asks the store whether an object exists, and the store
  answers yes for an object that only an about-to-be-dropped generation retains.

`collect`'s existing re-read of `state.pb` does not help: `state.pb` does not move until the
capture finishes, so the check sees nothing and the deletes proceed.

### The fix is a gate, not a marker

`CaptureGate` in `sidecar.rs`: one `tokio::sync::Mutex` shared by the capture path and
`retention_loop`, which are sibling tasks in the same `JoinSet` and were previously uncoordinated.
A capture holds it from the first upload until the manifest exists -- from that moment the base is
the newest, is therefore always retained, and its slabs are reachable again.

**The asymmetry is deliberate: a capture waits for a pass, a pass skips rather than waits.** The
capture is the work; reclamation is a periodic sweep that loses nothing by running one interval
later. The gate is taken *before* the lease renewal, because a pass that will not run needs no
fence and `writer_lease_loop` owns liveness, and it is held across the survey and the plan rather
than only across the deletes -- a pass that planned before the capture and deleted after it would
be the same bug.

**One in-process gate is the whole of what this needs**, because the writer lease already fences a
second writer. No marker object, no new durable state, no format change. A crash mid-capture is
unaffected: the objects it leaves are named by no manifest at all, which is the unreachability the
next pass exists for.

### The test, and the mutation that proves it is a test

`a_capture_in_progress_keeps_a_pass_off_an_orphan_slab` puts a slab object no manifest names into
a real `file://` archive, holds the gate the way `publish_captured_base` holds it, drives the real
`retention_loop`, and asserts the skip was reported, no pass completed, and **the object is still
there**. Then it releases the gate and waits for the same object to go. Without that second half
it would pass against a loop that never ticked.

Neutering the gate check makes it fail at `passes_total` 1 against 0, which is the confirmation
worth having: an orphan slab really is deletable, so the first half is not asserting a tautology.

### What else came out of it

Two things, both small and both in the same path.

- **`run_with_shutdown`'s doc comment was sitting on `retention_loop`.** The same mis-stitch class
  as `33e9670`, one line this time: "Run until `shutdown` resolves or an archive task fails."
  described a function three hundred lines further down. Returned to it.
- **`archive_reclamation_skipped_total` now has two causes and documented one.** The counter, its
  `pass_skipped` doc and `docs/operations/backup.md` all said "the writer lease was not renewed".
  The operator-facing text now names the second cause and says what a steady climb with no
  completed pass between the skips means: the reclamation interval is shorter than the capture,
  and the interval should be raised. That is a real reading on a 500 GiB database, where the first
  capture is long.

`gate.sh` passed. `gate-pg.sh` was not run and does not apply: `yesno-server-utils` has no Bazel
target and nothing here reaches `yesno-e2e`.

## 2026-10-15 — Measured: what a generation re-sends tracks the database, not the change

Phase 0's economics were argued from a churn rate and never measured against a running archive.
Measuring them produced a number that does not refute the plan and does narrow it sharply, and a
scenario that covers a dependency nothing else in the suite touches.

### The instrument

`inspect_archive` gained `slab_objects` and `slab_object_bytes` -- every object under
`db/<uuid>/slabs/`, whichever generation wrote it. The pair with `base_object_bytes` is what makes
sharing observable at all: the manifest says what a base **names**, these say what the store was
made to **hold**, and the difference between two readings is what a generation cost.

Construction: one shard, N single-ordinal keys through Flight, checkpoint, base generation 1; stop
the sidecar, write `CHURN` more keys, exceed the leader's 64 KiB hard WAL cap so the reconnect
must re-root, checkpoint, base generation 2. Probe at `.agents-workspace/tmp/dedup-probe/`.

### The numbers

All bytes; "pieces" are the 2 MiB content-addressed objects a base file is cut into.

| keys    | churn  | gen 1 pieces | gen 1 bytes | gen 2 names | gen 2 stored | shared        |
| ------- | ------ | ------------ | ----------- | ----------- | ------------ | ------------- |
| 50 000  | 2 000  | 3            | 4 202 496   | 4 202 496   | 4 194 304    | 8 192 ( 0.2% )|
| 300 000 | 2 000  | 5            | 8 396 800   | 8 396 800   | 6 291 456    | 2 105 344 ( 25% ) |
| 900 000 | 2 000  | 11           | 20 979 712  | 20 979 712  | 10 485 760   | 10 493 952 ( 50% ) |
| 900 000 | 20 000 | 11           | 20 979 712  | 20 979 712  | 10 485 760   | 10 493 952 ( 50% ) |

**The last two rows are the finding.** A tenfold increase in churn -- 2 000 keys to 20 000 -- moved
the stored bytes by **zero**. The dirty set is a property of the database's layout, not of how much
changed. Two further controls came out identical: churn as *fresh* keys rather than overwrites
( ruling out the freed-chunk and slab-metadata explanations ), and churn at the low end of the key
space rather than the high.

So in this shape a generation costs a roughly constant **fraction** of the database -- 67%, 60%,
45% re-sent as the database grows -- and content addressing buys about 2x rather than the 20x the
pricing entry derived from a 5% churn rate.

### Why this does not refute phase 0, and what it does do

**The regime that was priced is not the regime that was measured.** These databases are *index*:
single-ordinal keys, payload negligible, so a checkpoint's shadow-paged index rewrite touches a
large fraction of the file. The consumer's shape is the opposite and the plan said so on 2026-10-14
-- "the index is about 0.25% of the key's bytes" at 60 MiB per key -- so there the frontier a
checkpoint advances through is small and payload pieces are untouched. The 20x may well hold there.

What has changed is the standing of the claim. **It was general and is now shape-dependent, and the
shape it was argued for remains unmeasured.** Phase 0 is still correct work and still ships; the
bandwidth figure in the pricing entry should be read as conditional on a payload-dominated
database, which no test here constructs. Filed as `base-dedup-unmeasured-in-the-payload-regime`.

### The scenario, and what it is actually for

`e2e/scenarios/base_dedup.py`, 22 s standalone, and bought by the restore at the end rather than
by the ratio. The suite total moves more than that between runs on this machine -- 251 s before
the fixture, 206 s on the gate that includes it -- so the honest statement of the cost is the
scenario's own time, not a delta against a total that will not hold still.

**A generation whose manifest names objects an earlier capture wrote is a new kind of dependency**,
and nothing in the suite exercised it. The unit tests cover the uploader on synthetic files;
`pitr_retention.py` restores after a sweep without asking where the bytes came from. The way this
fails is a base that verifies, lists and plans correctly and then cannot be read back -- so the
load-bearing assertion is a restore of generation 2 that reads a key the churn never touched.

The ratio is printed and **deliberately not asserted**, with the measurement above recorded in the
file's header as the reason. Pinning a number from the one shape that cannot represent the
workload would be pinning the wrong one. Two things are asserted besides the restore: that
generation 1's stored bytes equal exactly what its manifest names -- a capture that left an
unnamed object would show up here as an orphan before reclamation had to find it -- and that
generation 2 stored strictly less than it named, which is the mechanism and fails only if sharing
stops entirely.

## 2026-10-15 — The payload regime, measured: a generation costs what changed plus one piece

Closes `base-dedup-unmeasured-in-the-payload-regime`, filed hours earlier in the entry above. The
answer is the one phase 0 was argued from, and it is sharper than the argument was.

### Getting at the regime at all

The filed item said this needed a widened `flight_put` or a route through `db_insert_range`,
because the Flight write wire carries one row per set bit and a payload-dominated body cannot go
through it. **Neither was needed.** `db_open` and `srv_config` both resolve their name through
`World::scenario_path`, so a body built through the library sits in exactly the directory the
daemon then opens. Build, checkpoint, close, launch.

**The first attempt measured nothing, for a reason worth keeping.** A body of twenty contiguous
`db_insert_range` keys spanning 335 million ordinals came to **6 MB** -- a contiguous range is a
run container, four bytes an interval, so the densest-looking construction available is also the
cheapest. Stride 16 is what produces payload: 4096 ordinals in every 65 536-wide chunk, which is
`ARRAY_MAX`, so 8192 bytes of payload against about 20 bytes of index.

### The numbers

Body of 10 keys, stride 16. `added` is what generation 2's manifest names beyond generation 1's;
`grew` is what the store actually had to hold for it.

| body    | gen 1 pieces | gen 1 bytes | churn   | added     | grew      | overhead  |
| ------- | ------------ | ----------- | ------- | --------- | --------- | --------- |
| 25 MB   | 14           | 25 174 064  | 12 000  | 2 097 104 | 4 194 304 | 2 097 200 |
| 46 MB   | 24           | 46 145 584  | 12 000  | 2 097 104 | 4 194 304 | 2 097 200 |
| 25 MB   | 14           | 25 174 064  | 120 000 | 4 194 256 | 6 291 456 | 2 097 200 |

**The overhead is identical to the byte across all three** -- 2 097 200, which is `SLAB_SIZE` plus
48. Double the database: unchanged. Multiply the churn by ten: unchanged, and `grew` rises by
exactly the data that was added. So in this regime a generation costs **what changed plus one
2 MiB piece**, and the saving improves with database size without bound.

Set against the previous entry's index-dominated measurements, where generation 2 named *nothing*
new -- `added` of zero -- and still stored 3 pieces at 300 000 keys and 5 at 900 000, the
distinction is clean and is about one thing: **the region a checkpoint rewrites tracks the index.**
Payload pieces are not touched, so they are named rather than sent; index pieces are rewritten
wholesale, and in a database of single-ordinal keys that is most of the file.

That is the mechanism the plan asserted on 2026-10-14 from the 0.25% index ratio at 60 MiB per key,
now measured rather than inferred. **The 20x bandwidth figure stands for the consumer's shape**,
and the qualification the previous entry attached to it is answered rather than left open.

### The fixture now builds the regime that matters

`base_dedup.py` was rewritten rather than duplicated -- a second archive scenario would have cost
another 27 s for a worse question. It builds the payload body, captures two generations, and
asserts the bound this entry measured: `grew - added <= 2 * SLAB_SIZE`, which has 2x headroom over
the 2 097 200 observed and fails if the per-generation rewrite starts growing with the database.
The index-regime figures stay here, with their construction, which is where a number that is not
asserted belongs.

The restore at the end is unchanged and is still the load-bearing part: generation 2's manifest
names pieces the *first* capture uploaded, and a key the churn never touched comes back only if
those are fetched. 27.9 s, both gates green.

## 2026-10-15 — A reclamation pass already holds the listing, so it can say what the archive has lost

Phase 0 made a base file a set of content-addressed pieces, and the three increments since then
have been about what that buys and what it costs. This one is about what it **breaks that nothing
was watching**: an object's age stopped being evidence that anything still needs it.

### The hazard, stated precisely

A slab is named by every later generation whose checkpoint did not rewrite it, and is deliberately
not re-uploaded when that happens -- that is the saving the last two entries measured. The
consequence nobody had written down is that **its last-modified time stops advancing while it stays
live**. Last-modified is exactly what an object-store lifecycle rule keys on. So a rule expiring
objects after 90 days now deletes pieces of the base being written today, and `backup.md`'s existing
warning -- which argued from WAL being anchored to an older base -- was arguing the weak version of
the case.

Before phase 0 that could not happen. A base owned its files under its own prefix, every one of them
uploaded when the base was captured, so the whole base aged together and an age rule that spared the
base spared its files.

### The check costs nothing, which is why it belongs in the pass

`gc::plan` already receives a complete listing of the database prefix and already computes what the
retained bases name -- `keep_files` and `keep_slabs` exist so it can decide what to delete. Asking
the opposite question is a set difference over data in hand: **no round trip, no second survey, no
new configuration**. It is now `GcPlan::missing`, reported in the pass summary line, published as
`yesnod_archive_missing_objects`, and logged at warning level with one example key beside the count.

The metric is the mirror of `yesnod_archive_unrecognized_keys` and the more urgent of the two. That
one says the archive is too big and will grow without bound; this one says the archive is
*incomplete*, does not heal, and that no later pass repairs it. Without the gauge the condition
surfaces at a restore, which is the one moment nobody wants to discover it.

Scope is deliberate: only what a base names directly, its file objects and their slabs. WAL
reachability is a chain walk rather than a set membership, and `restore` already refuses a chain
with a hole in it before it fetches anything.

### A bug fell out of writing the check

`plan` inserted `file.object_key` into `keep_files` unconditionally, and a slab-addressed file
carries the **empty string** there -- its bytes are under `slabs/`, named by content, so it has no
object of its own. That was harmless while the set was only ever consulted ( no listed key is the
empty string, so it matched nothing ). Searching the other way round it is not harmless: every
slab-addressed file in every retained base would have been reported as an object the store had lost,
which is a loud false alarm on exactly the deployments phase 0 was built for. Guarded, and the guard
is mutation-checked -- reverting it makes `a_slab_object_survives_while_any_retained_base_names_it`
fail with `missing: [""]`.

### What the end-to-end suite gained, and what it does not claim

`base_dedup.py` built two generations and restored the second; it never swept. It now runs one real
reclamation pass between the two, with a window of zero and `min_bases` of 1, so the **first
generation is pruned** -- and then restores. Measured: 14 pieces in generation 1, generation 2 names
13 of them, the sweep deletes 3 objects ( the old manifest and the 2 pieces only it named ), and the
restore reads back a payload key the churn never touched. Those bytes were uploaded by the
generation that no longer exists. That is the cross-generation dependency, exercised through the
shipped reclaimer rather than a unit test's synthetic manifests.

Be clear about what the new `missing == 0` assertion there does and does not do. The plan is
computed before the pass's own deletes, so a zero is a statement that the archive was whole when the
sweep surveyed it -- a precondition, not a verdict on the sweep. **The restore is still the thing
that would catch a wrong deletion**, and it is placed after the sweep for that reason.

Cost: the scenario runs in 4.1 s. Gates: `gate.sh` and `gate-pg.sh`, both, because the diff reaches
`yesno-e2e`, which Bazel builds.

## 2026-10-16 — The reclamation preview had been written and never wired to anything

`gc::plan_for` has carried the doc comment "Safe to run against a live archive, and what an
operator should look at before enabling reclamation" since it was written. It had **zero callers**
anywhere in the workspace. `yesnoctl` offers `checkpoint`, `basebackup`, `restore` and
`seed-follower`, and nothing else; `backup.md` tells an operator to weigh a retention window and
then hands them no way to see what one would do.

So `--retention-window 7d` was a flag whose effect is irreversible and whose consequences were
unpreviewable, and the dry run that would have fixed that existed, compiled, and was unreachable.
It is now `yesnoctl archive-plan`.

### Two questions, one pass, and the window is optional

The obvious use is the preview: what would a pass with this policy delete. The one I did not expect
to be the more valuable is what happens when `--retention-window` is **omitted**. The policy then
has a window no base can fall out of, the horizon lands at the epoch, every base is retained, and
nothing is proposed for deletion -- so the whole report is `missing`: what the bases name and the
store does not hold.

That matters because **reclamation is off by default**. Yesterday's
`yesnod_archive_missing_objects` is published by a reclamation pass, so exactly the deployments
most exposed to a lifecycle rule eating their content-addressed slabs -- the ones that never
enabled reclamation and assumed lifecycle rules would handle it -- were the ones with no way to
learn. Without a window the command is an integrity check, and it is the right thing to run after
any change to bucket lifecycle, replication or access policy.

It takes **no writer lease**. Taking one would fence the sidecar that owns the prefix out of its
own archive for the lease's term, and nothing here writes. A concurrent capture can make the
delete count optimistic, because objects uploaded after the listing are not in it; it cannot
produce a false `missing`, because a manifest is published after every object it names.

### What the test asserts that the numbers do not

`a_preview_reports_a_lost_object_and_removes_nothing` counts the files under the store before and
after. The counts are the point. An operator reaches for this command precisely when they are not
yet willing to let anything be deleted, so a test that checked only the reported numbers would miss
the single property they are relying on.

### A fixture moved, and the reason is worth recording

The test needs a real `ArchiveStore`, and `gc`'s own test manifests cannot be fed to one: they are
built for `plan`, which is pure, and they fail `validate_base_manifest` on a one-byte uuid and an
absent history anchor. `metrics` already had the smallest archive that passes. It is now
`src/fixture.rs`, `#[cfg(test)]`, for the reason `lib.rs::ctx` gives for living where it does --
neither module owns it. `metrics` asserts what a pass publishes, `gc` asserts what a pass decides,
and both need the same archive on disk.

## 2026-10-16 — One manifest this build could not read ended reclamation for the whole archive

Found while reading `survey` for the preview command, not by a failure. The loop was:

```rust
let manifest = pb::BaseManifest::decode(store.get_bytes(key).await?)?;
validate_base_manifest(&manifest)?;
```

Two `?`s on a per-object property, inside a loop over every manifest under the prefix. **One
manifest this build cannot read therefore ended the pass**, and the next pass, and every pass after
that -- no plan, no gauges, no deletions, the bucket growing without bound. The sidecar logged
`unsupported base-manifest schema 3, expected 2` once an interval, and that message does not say
which of an archive's thousands of objects it is about.

That is precisely the failure the module's own design argues against everywhere else. `classify`
returns `Unrecognized` rather than guessing, the doc says an unrecognized key is "a newer writer's,
or a hand-placed file, and either way guessing is how a reclaimer becomes a data-loss incident",
and such keys are counted and reported. The conservative treatment stopped at the *key* and never
reached the *contents*.

### Why it cannot simply skip the manifest, and what it does instead

A manifest is not an object to be kept -- it is the thing that justifies keeping other objects.
Every deletion is reachability from the manifests, and one that will not decode may name any slab
in the store. There is no conservative subset: the objects such a manifest protects are exactly the
ones nothing else vouches for.

So the pass **runs, reports, and deletes nothing**. Be honest about what that buys, because
reclamation is halted either way. What changes is that the gauges are published, the offending key
is named with its reason, and the halt is a distinct alertable state rather than something an
operator has to infer from a deletion count that has gone flat -- which is also what a healthy
archive with nothing to reclaim looks like. Hence
`yesnod_archive_unreadable_base_manifests` rather than folding it into `unrecognized`.

**A fetch failure is deliberately not treated this way.** `store.get_bytes` failing is transient
and the next pass should simply try again, so it still ends the survey. Only the bytes being wrong
is a property of the object.

### The test is a pair, because one half of it would pass vacuously

`a_manifest_this_build_cannot_read_halts_deletion_and_names_itself` plans twice over the same real
store. The first plan has a spent WAL object to remove and removes it; then a manifest with
`schema_version: 99` is written and the second plan deletes nothing. Asserting only the second
would hold just as well on an archive with nothing to reclaim.

### The same lesson as the ENOENT entry, one layer out

`lib.rs::ctx` exists because `std::io::Error` carries no path and the `?` that boxes it is where the
only identifying information is lost. This is the same shape with an object key instead of a path,
and it had the same consequence: a true message that could not be acted on. The unreadable list
carries `"{key}: {error}"`, so the report names the object and the reason together.

### Postscript: the gate caught what the local loop structurally cannot

The first gate run on this change failed, and not on a test: `cargo doc` refused
`public documentation for 'gc' links to private item 'planned'`. The local lint loop in CLAUDE.md
is clippy, `fmt --check` and `cargo test -p yesno-core`, and **none of the three can see an
intra-doc link**. Only `cargo doc` resolves them, and it runs in the gate rather than in the loop.

Worth knowing rather than worth changing: a private helper is the natural thing for a public doc
comment to want to point at, so this is reachable any time a `pub` item's documentation explains
itself by naming the function that implements the rule. The fix is to state the rule in the doc
comment instead of linking to where it lives, which is better writing anyway -- the field now
carries the reasoning rather than a pointer to it.

## 2026-10-16 — The same defect on the restore path, where it costs the recovery rather than the sweep

Having found it in `gc::survey` by reading, I looked for the shape elsewhere: a `?` on a per-object
property inside a loop over every manifest. `restore::list_bases` had it, through `try_collect`:

```rust
let manifest = pb::BaseManifest::decode(store.get_bytes(&key).await?)?;
validate_base_manifest(&manifest)?;
```

**This one is worse than the reclamation case.** There, one unreadable manifest halts the sweep and
the bucket grows. Here, one unreadable manifest anywhere under `db/<uuid>/term/` failed **every
restore and every `--inspect`** -- including a target that manifest has nothing to do with, and
including bases this build wrote and can read perfectly. It is a failure discovered during a
recovery, which is the worst moment there is to discover anything.

### The fix is easier here, and the reason is worth stating

Reclamation could not simply skip: a manifest there *justifies keeping* other objects, so one that
will not decode may name any slab and there is no safe subset. On the restore path a manifest is a
**candidate recovery root and nothing else**. One that will not decode is simply not a candidate,
and skipping it costs nothing it could have offered.

Skipping is safe only because it is reported. A quiet skip changes which base a restore roots at
without saying so, which is why the warning is emitted from `list_bases` itself -- the one place
that learns of them -- and why the "no base at or below target version V" error now says how many
were skipped. Without that, the message reads as "this archive never held one" while the base that
answers it sits there unread.

### Two asymmetries, both deliberate

**A fetch failure is still fatal**, here as in `gc`. A restore that quietly rooted at an older base
because one GET timed out would answer a different recovery point than it was asked for. Only the
bytes being wrong is a property of the object, and that will not resolve on a retry.

**The tip is still fatal.** `--target-version` omitted asks for the durable tip, which names one
specific manifest through `state.pb`. If that one cannot be read, rooting at an older base would
answer a different recovery point under the name the operator asked for -- worse than refusing. The
message now carries the key, which it did not.

### Mutation-checked

Both tests fail under a sabotage that restores the old behaviour ( `list_bases` returning `Err` on
the first unreadable manifest ), with the good base present and selectable. The second test is the
one that matters for the error text: it asserts both that the target is named and that the skipped
count is.

`cargo doc -p yesno-server-utils --no-deps` was run locally this time, before the gate, which is
the only change the previous entry's postscript asks for.

## 2026-10-16 — Finishing the sweep: the WAL descriptor loops, and where fatal is still right

Two entries today fixed the same shape in two places. Rather than stop at two, I swept every
`BaseManifest::decode` and `WalObject::decode` in the crate. The remaining ones split cleanly, and
the split is the content of this entry: **the question is never "is a decode failure fatal", it is
"does this object have an alternative".**

### Changed: both loops over the term's whole WAL history

`load_wal_descriptors` fetches one descriptor per WAL object in the **entire** leadership term,
then `chain_objects` selects the part a given restore replays. Most of that listing is history
below the base's cursor or above the target -- neither replayed nor reachable -- and one
undecodable object anywhere in it failed the restore.

Dropping it is safe for a reason specific to this path and worth stating: **`chain_objects`
refuses a chain with a hole in it.** A descriptor the restore actually needs therefore still stops
the restore, now with the object named by a warning; a descriptor it would have walked past no
longer costs it anything. The oracle was already there, failing closed; the `?` was pre-empting it.

`inspect`'s own loop is the same change for a weaker reason -- it is advisory output, and one
unreadable descriptor should not cost an operator the report of every window that is fine.

### Unchanged, and each for a stated reason

- **The durable tip** ( `load_base` with no target ) and **the sidecar's active base**
  ( `wal_loop` ). Both name *one specific manifest* through `state.pb`. There is no alternative to
  fall back to, and rooting at an older base would answer a different recovery point under the
  name the caller asked for. Both now put the object key in the message, which neither did.
- **A manifest a base capture just built** ( `put_base` ). Validating our own output before
  publishing it; a failure is a bug in this process, not damage in the store.
- **Escaping the database or term prefix.** A well-formed object in the wrong place is a different
  claim from bytes that will not parse, and it stays fatal on the replay path.
- **Every fetch failure, everywhere.** Transient, and the retry is the next pass or the next
  invocation.
- **WAL bodies in `assemble_wal`.** Those are the objects being replayed, checked against their
  descriptors. By then there is no "this one is not needed" left to say.

### The rule the three entries add up to

An object that *is* a candidate -- a recovery root, a descriptor in a listing -- can be skipped
when it cannot be read, provided the skip is reported and some later check still fails closed on
the ones that mattered. An object that *justifies* other objects, or that the caller named
specifically, cannot be: there is nothing for the operation to mean without it.

## 2026-10-16 -- The archives that needed the integrity gauge were the ones that never published it

Three days of work put an integrity check into the reclamation pass: `GcPlan::missing`, the set
difference between what the retained bases name and what the listing holds, published as
`yesnod_archive_missing_objects`. Yesterday's entry on `yesnoctl archive-plan` noticed the gap and
left it open:

> reclamation is off by default ... exactly the deployments most exposed to a lifecycle rule
> eating their content-addressed slabs -- the ones that never enabled reclamation and assumed
> lifecycle rules would handle it -- were the ones with no way to learn.

The command closed it for an operator who runs a command. It did not close it for a dashboard, and
a hazard whose whole character is that nobody notices until a restore is not one to leave to
someone remembering to ask.

### The pass was already the right shape; only its spawn condition was wrong

`run_with_shutdown` spawned `retention_loop` inside `if let Some(policy) = retention`. Everything
inside the loop that is worth having with reclamation off -- the listing, the manifest reads, the
reachability computation, the three gauges, the capture exclusion -- was gated on the one decision
that is about *deleting*. So the loop now runs unconditionally and takes `Option<RetentionPolicy>`,
and the two places the modes differ are the two places they should: a survey calls `gc::plan_for`
rather than `gc::collect`, and it does not renew the writer lease first, because nothing it does
needs the archive to still be ours.

The survey's policy is a new `RetentionPolicy::SURVEY`, which opens both axes as far as they go --
`window_micros: u64::MAX` and `min_bases: usize::MAX`. Either alone would retain every base; both
are set so that no later change to how the floor is computed can quietly make a survey drop one.
What the plan then reports is the strongest form of the check: not "can the bases this policy
would keep be restored" but "can every base in this archive be restored".

### The one thing a survey must throw away

A plan made with `SURVEY` still proposes deleting WAL below the oldest base's cursor, because that
is unreachable however many bases are kept. The loop clears `plan.delete` before counting the pass.
This is not cosmetic. `pass_completed` adds `plan.delete.len()` to `archive_objects_deleted_total`,
and a counter of deletions that moves while nothing is deleted is worse than no counter -- it is
the metric an operator would use to confirm that a survey-only sidecar is behaving. Clearing
`delete` to mean "this pass will remove nothing" is the same idiom `gc::planned` already uses for
an unreadable manifest.

`a_sidecar_with_reclamation_off_still_surveys` is built so neither half is vacuous: the fixture is
missing an object a live base names *and* holds a spent WAL object below the only cursor. Removing
the `plan.delete.clear()` line makes the deleted counter read 1 while the file is still on disk,
which is exactly the lie the clear exists to prevent.

### Why a survey takes the capture gate, and the preview does not

Yesterday I wrote that a concurrent capture "cannot produce a false `missing`, because a manifest
is published after every object it names". That is true of the publication order and not quite true
of the survey, and the loop is where the difference starts to matter.

A listing is served in key order, and `slabs/` sorts before `term/`. A capture running alongside an
ungated survey can therefore upload its slabs *after* that part of the listing was served and
publish its manifest *before* the manifest keys were read -- and the survey reports objects as
missing that are sitting in the store. The window is narrow and the next pass clears it. But
`archive_missing_objects` is documented as a condition that does not heal, which is the whole
argument for alerting on any non-zero value, so a transient false reading costs more here than the
listing it would save. The loop takes `CaptureGate::reclaiming()` for a survey exactly as it does
for a reclaiming pass. `yesnoctl archive-plan` keeps the race: it has no gate to take, it is run by
someone who is watching the output, and a preview that fenced the sidecar out of its own archive
would be a worse trade.

### What was deliberately not renamed

`archive_reclamation_passes_total` now counts surveys as well, and its help text says so. Renaming
a published family to `archive_passes_total` would be more accurate and would break every dashboard
and alert already written against it, for an accuracy nobody is confused by once the help string is
read. The family name stays; the help string carries the correction, and points at
`archive_objects_deleted_total` as the one that tells the two modes apart.

### A split doc comment, found on the way past

`download_slab_file` in `restore.rs` had been inserted into the middle of `object_layout`'s doc
comment, so the slab downloader's documentation opened with "Where a base object's bytes belong,
and how many of them there are" and `object_layout` was left carrying the sentence fragment "every
archive written before sparse objects existed reads." Both halves rejoined their own functions.
Nothing catches this: each comment is well-formed, `cargo doc` renders both without complaint, and
only reading them in order shows the seam.

## 2026-10-16 -- One lost object, and no way to say what it cost

`yesnod_archive_missing_objects` has been published for two days and the operator guide tells
people to page on any non-zero value. Reading the page it would produce, the number does not
answer the first question anyone asks next: **how bad is it.** The count is in objects, and the
unit the operator acts in is recovery points.

Those two units came apart the day base files became content-addressed pieces. A slab that three
generations left unchanged is named by all three and stored once, which is the whole point of
phase 0 -- and it means **one** missing object can cost every generation in the archive, while a
hundred missing objects can all belong to one old base nobody would ever restore. The counts are
identical in the first case and the second; the decisions are opposite.

Worse, it is not an attribution an operator can do by hand. A slab's key is its SHA-256, so the
key says nothing about who named it. Working out which generations are affected means fetching
every base manifest and expanding its extents -- which is exactly what the pass just did.

### `GcPlan::damaged_bases`

So the same walk that produces `missing` now also attributes it. A second pass over the retained
manifests, run only when `missing` is non-empty, collects the manifest key of every base naming at
least one absent object. The healthy case -- the one that runs every hour forever -- does no extra
work at all.

`one_lost_slab_costs_every_generation_that_named_it` builds the shape the feature exists for: three
generations, each with its own slab and one they share. Dropping the shared slab gives
`missing.len() == 1` and `damaged_bases.len() == 3`; dropping the oldest generation's own slab
gives `missing.len() == 1` and one damaged base. The two halves differ in no other number, which is
the argument for the field.

### The distinction the counts still cannot draw

Even `damaged_bases=2` does not say whether tonight's restore works. Holes in old history and a
hole in the base a restore picks by default are different emergencies. Both lists are sorted by
key, and for a base manifest key the term and generation are zero-padded to fixed width, so
lexicographic order *is* retention order and the last entry of each is the newest. When
`damaged_bases.last() == retained_bases.last()` the sidecar logs at error level, separately from
the warning that carries the counts. That comparison is the cheapest useful thing in this commit.

The gauge is `yesnod_archive_damaged_bases`, and the guide now says to compare it against
`yesnod_archive_retained_bases`: equal means no recovery point in the archive is usable.

### A correction carried into the code

Yesterday's entry recorded that a concurrent capture cannot produce a false `missing`. The
`gc::run` doc comment said the same thing, and it is wrong for the key-order reason set out in the
survey entry above: `slabs/` sorts before `term/`, so a listing can miss a capture's slabs and
still read the manifest that names them. The doc comment now states the race and why the command
accepts it while the sidecar's survey excludes it, and `backup.md` tells the reader to re-run the
command if it reports a loss during a base copy. A wrong reassurance in a doc comment is worse than
no comment, because the next person to touch the code will rely on it.

## 2026-10-16 -- Closing the loop: what a restore says when it meets the hole, and what a check exits with

Two ends of the integrity work were still loose, and both are about the moment the reporting leaves
this process.

### The restore said the least useful true thing

A restore reaching an object the archive no longer holds produced, verbatim:

```
Object at location /.../db/1111.../slabs/2222... not found: No such file or directory (os error 2)
```

Every word of that is true and it is close to the least helpful form the truth could take. A slab
is named by its SHA-256, so the key says nothing about **which file wanted it**, **where in that
file it belongs**, or **whether anything else is gone** -- and the first two are known only in the
frame that was fetching it. The third is known by `archive-plan` and nowhere else, which matters
more than it looks: a restore stops at the first absent object, so it reports one, and an operator
who fixes or works around that one simply meets the next. What they need is the set.

So both fetch paths now match `object_store::Error::NotFound` specifically and build a message
naming the base file, the byte range, the key, and the command that enumerates the rest. Other
fetch failures are left alone beyond the file name and range: they are transient and a pointer at
an integrity command would be a wrong diagnosis. `a_restore_that_meets_a_lost_object_says_what_wanted_it`
pins all four parts.

### A check that always exits zero is not a check

`backup.md` has been telling operators to run `yesnoctl archive-plan` after any change to bucket
lifecycle, replication or access policy. The obvious way to honour that is a cron or a CI step, and
until now the command printed its verdict and exited 0 no matter what it found.

It now exits **2** when the archive is not whole. Two is deliberate rather than one: a damaged
archive and an unreachable store are entirely different nights, and collapsing them into a single
non-zero code would make the check's only machine-readable output ambiguous in exactly the case it
exists for. One stays what it has always meant -- the command itself failed.

The verdict is `GcPlan::is_whole`, and what it leaves out is the interesting half.
`unrecognized` is excluded: an archive sharing a prefix with a newer writer has objects this build
does not classify, which deserves a look and must not turn a nightly check red, because a check
that goes red for a known-benign reason stops being run. `delete` is excluded because a pass having
work to do is the healthy case. `unreadable_bases` is included, even though it is not damage in the
same sense, because a pass that cannot read a manifest has not actually checked anything -- exiting
0 there would report "whole" on the strength of a survey that did not happen.

The plumbing is a small `Done { line, code }` in `yesnoctl`, so the four commands that have nothing
to say about exit codes say nothing: `Done::ran(line)`. Only the one command that answers a
question rather than performing an action sets a code. `code` is a `u8` converted at the process
boundary rather than an `ExitCode`, because `ExitCode` has no `PartialEq` -- a status nothing can
assert on is not a contract, and the mapping is the part worth pinning.

### A self-inflicted red gate, recorded because the cause is not obvious

The first gate run after this work failed in `Doc-tests yesno_e2e` with `can't find crate for
yesno_server_utils`. Nothing was wrong with the change. I had run a `cargo run -p yesno-server-utils`
smoke test **while the gate was running**, which rebuilt the crate under a new metadata hash and
left the doctest step linking against an rlib that no longer existed. The workspace has one shared
target directory on purpose, so a concurrent cargo invocation is not isolated from the gate -- it
waits on `.cargo-lock` for the build and then invalidates artifacts the gate has already resolved.
Run nothing else under cargo while a gate is running.

## 2026-10-16 -- A check whose two sides are both derived by code has to be tested against neither

`missing` compares what the retained manifests name against what the store holds. Both sides of
that comparison are produced by code in this repository: the uploader writes a slab to
`db/<uuid>/slabs/<sha256 of the contents>`, and the planner recomputes that key from the
manifest's extents. **Nothing forces the two derivations to agree**, and every test written so far
shares one of them.

The consequence is the kind of hole that outlives a release. If the derivations drift, `missing`
reports nothing for ever -- and every assertion in the suite still passes, because the only
end-to-end assertion about it is `base_dedup.py`'s `missing == 0` on a whole archive, which is
exactly what a check that can never fire also reports. The unit tests are no help either: they
build their archives from the same `slab_key` the planner calls.

So `archive_integrity.py` takes an object away from an archive the shipped sidecar actually wrote,
and requires the pass to notice. Two new harness verbs, both narrow:

- `srv_archive_lose_slab(dir)` deletes the lexicographically first slab object and returns its key.
  Deterministic, and it is the specific damage the whole feature exists for -- a lifecycle rule
  removing an object while the manifests that name it stay exactly as they were. Truncating a file
  or removing a manifest is a different failure.
- `srv_restore_error(dir, target, version)` returns the restore's error instead of raising it,
  following `srv_archive_second_error`. What is under test is what the operator is told.

The scenario asserts the archive is whole *before* taking anything, which turned out to be the
assertion that caught the mutation.

### What the sabotage showed

Flipping one bit of the hash in `plan`'s `keep_slabs` derivation does not make the holed archive
report two losses instead of one. It makes the **whole** archive report three, and the scenario
stops at the first check:

```
AssertionError: {'deleted': 3, 'retained_bases': 1, 'unrecognized': 0, 'missing': 3, 'damaged_bases': 0}
```

That is the drift failing loudly in the direction nobody would have predicted -- a false alarm on
a healthy archive rather than silence on a broken one -- and it is only visible because the
scenario establishes the healthy reading first. A test that went straight to the damaged case
would have seen `missing: 3` and passed its `>= 1`.

The same output shows an invariant worth naming: `missing` non-empty with `damaged_bases` zero is
unreachable in correct code, because every entry in `missing` came from some retained base's own
names. Here it appears because the attribution walk and the collection walk disagreed, which is
precisely the drift. It is left as an observation rather than an assertion in `src/` -- the
scenario covers the case, and a runtime check for a structurally impossible state is not worth the
line.

## 2026-10-16 -- A four-shard bootstrap of an empty database took 15 seconds, and none of it was the data

`follower-bootstrap-from-the-leader-is-serial-across-shards` has been open since 2026-10-14,
blocked on a judgement about the failover contract: parallelising the loop means hoisting
`check_leader` out of it, and that turns a per-shard fence into a per-bootstrap one. Before
spending that, I measured what the serial loop actually costs.

A four-shard leader, `repl_bootstrap` per shard, timed from the harness:

| database | per shard | four shards |
| --- | --- | --- |
| 24 ordinals | 3723, 3856, 4067, 3804 ms | 15 453 ms |
| 8 192 000 ordinals | 3756, 3675, 3677, 3645 ms | 14 755 ms |

**Raising the payload by a factor of three hundred and forty thousand changed nothing
measurable.** The transfer was never the cost, so parallelising transfers was never the fix. A
shard image is grown to a whole 1 GiB mapping segment at creation, and `stream_base_snapshot`
read every byte of it to find out which parts were holes.

### The comment that said not to do this also said when to

`stream_base_snapshot`'s own documentation had considered the fix and declined it:

> `SEEK_DATA` would let the leader skip *reading* the holes as well, and is not used: it needs a
> `libc` call and the unsafe rules that come with it, to save a scan whose cost is memory
> bandwidth on a one-off operation. **Revisit only if a leader's CPU during bootstrap is ever
> shown to matter.**

That is a well-formed decision -- it names its own falsifier -- and the falsifier had arrived. The
reasoning was sound and the premise was wrong in one specific way: "a one-off operation" is true,
and "whose cost is memory bandwidth" quietly assumed the cost scaled with the data. It scaled with
the *apparent* size, which for this file is a constant gigabyte whatever the database holds.

### What changed

`next_allocated` walks the file with `SEEK_DATA` / `SEEK_HOLE` and the loop reads only the runs it
reports, never past the end of the current run -- an image alternating small runs and holes would
otherwise read more than the old loop did. The all-zero test is kept rather than replaced: the two
filters compose, one skipping what was never written and the other what was written and is zero.
Any refusal from the kernel degrades to one run covering the whole remainder, which is exactly the
old behaviour, so a filesystem without hole support loses nothing. Only `ENXIO` from `SEEK_DATA`
means "nothing left".

| database | per shard, after | four shards, after |
| --- | --- | --- |
| 24 ordinals | 60, 60, 59, 58 ms | 239 ms |
| 8 192 000 ordinals | 57, 27, 22, 27 ms | 136 ms |

**15.5 seconds to 0.24.** The payload case is now faster than the empty one, which is the right
way round and was not true before.

### The unsafe, and what is tested

Two `libc::lseek` calls, which read and write no memory and move only the offset of a descriptor
this code opens for the probing and never reads from. The file is opened a second time
deliberately: `tokio::fs::File` tracks its own position and does its reads on the blocking pool,
so moving its descriptor's offset from underneath it would be interfering with it rather than
using it.

`every_written_byte_falls_inside_a_reported_run` asserts the property the whole thing rests on --
a run that is missed is a region the leader never reads and never ships, and the follower's image
is then quietly short in the middle. It deliberately does **not** assert that holes are excluded,
because a filesystem without hole support correctly reports one run covering everything, and that
assertion would be about the gate's filesystem rather than about this code. What exclusion buys is
measured above instead. Adding 1 to the reported start makes the test fail.

### Where the same cost still sits

The archive capture reads each shard image the same way for the same reason, and the comment in
`archive.rs` telling the reader not to reach for `SEEK_DATA` cited this decision -- so it has been
corrected rather than left pointing at a conclusion that no longer holds. That change is not this
one: the uploader also CRCs the whole file, holes included, so it would have to account for the
runs it skipped the way the restore side already does. Filed as
`archive-capture-reads-every-hole-it-does-not-upload`.

## 2026-10-16 -- The same gigabyte, read a second time by the capture

The entry above ends by filing `archive-capture-reads-every-hole-it-does-not-upload`. Measuring it
first, as before, because the point of the replication finding was that the shape of the cost was
not what the name suggested.

A four-shard leader holding **three ordinals**, timed from `srv_checkpoint` to the sidecar
publishing base generation 1:

```
capture ms 17341  files=9  object_bytes=12591104  apparent=4294975488
```

**17.3 seconds, 4.29 GB of apparent size, 12.6 MB of actual objects.** Worse than the bootstrap it
was split off from, for the same reason and in the same proportion.

### One helper, two callers, and where it lives

`next_allocated` moved out of `replication/mod.rs` into `yesno-server::sparse`, public. The
alternative was a second copy of two `libc` calls and their safety argument in
`yesno-server-utils`, which is one too many. `yesno-server-utils` already depends on this crate
and already takes the daemon's metric writers rather than restating them, so the direction is
established; nothing about "which parts of this file are there" is specific to replication.
`yesno-core` would be the other candidate and is the wrong one -- it owns the image *format*, and
this is about copying images.

### The cut does not move, only the reading

The uploader's loop is still whole `SLAB_OBJECT_BYTES` windows measured from offset zero, because
an extent boundary written by a capture is a window boundary a restore seeks to, and because the
dedup rests on that boundary matching the allocator's. Changing the cut to follow the filesystem's
runs would have been the natural-looking move and would have broken both. All the filesystem is
asked is whether a window is worth reading.

Two filters now compose where there was one: a window no run overlaps is never read, and a window
that is read is still dropped if its bytes are zero. They are not the same test -- a run of
*allocated* zeros passes the first and fails the second -- and keeping both is what makes the set
of uploaded objects identical to before. The measurement confirms it: `object_bytes=12591104`
before and after, to the byte.

A skipped window is still hashed, because the file's CRC covers its whole length.
`restore::crc_hole` already existed for the other end of exactly this and is now `pub(crate)`.

| | capture |
| --- | --- |
| before | 17 341 ms |
| after | 2 977 ms |

The existing tests turned out to be the right oracles and needed nothing added:
`a_sparse_file_uploads_only_its_slabs` already asserts the uploaded CRC equals the CRC of the
whole file read back, holes included, and its fixture builds genuine holes with `set_len` and a
seek. Removing the `crc_hole` call makes `an_entirely_empty_file_uploads_no_objects_and_still_has_a_length`
fail. One case was missing and is now covered: a file whose length is not a whole number of slabs,
with its only contents in the short final window -- which after this change is both the first
window read and a partial one.

### What is left, and a number that nearly misled me

`base_dedup.py` runs in 13.4 s, and I had it in mind as a 4-second scenario, so the first reading
looked like a regression. Rather than guess, I forced the old read-everything behaviour back in
place by pinning the run to the whole file and re-ran: **20.5 s**. The change made that scenario
35% faster too; the 4-second figure was simply wrong. Reaching for the measurement rather than the
explanation took two minutes and would have cost an afternoon the other way round.

What remains of a capture is mostly not I/O any more. With the `crc_hole` call removed entirely --
wrong, and for measurement only -- the same capture takes **899 ms**, so 2.1 of the remaining 3.0
seconds is hashing 4.28 GB of zeros at about 2 GB/s. `crc_hole`'s own comment predicted this and
named its falsifier the same way the other two did: "Revisit if a restore's apparent size ever
grows far past its real one." It is 4.29 GB against 12.6 MB. Filed as
`hashing-a-hole-costs-what-hashing-its-bytes-costs`, with the note that 2 GB/s may be the build
rather than the algorithm and is worth checking before anyone writes GF(2) matrix code.

## 2026-10-16 -- The numbers in the last two entries were debug builds, and the correction changes one conclusion

Before acting on `hashing-a-hole-costs-what-hashing-its-bytes-costs` I went to check its first
question -- whether 2 GB/s was the algorithm or the build -- and found the answer by reading
`crc_hole`'s own comment, which records **16.0 GiB/s on this host**. Eight times what I measured.
The difference is the profile: I ran every measurement in the last two entries with
`cargo run -p yesno-e2e`, and this repository's measurement fixtures use `--release`. TESTING.md
even says so, and says a host call costs 6.7 us in debug against 1 us in release.

So, re-measured in release, with the pre-change behaviour restored by pinning the run walk to the
whole file:

| | debug before | debug after | **release before** | **release after** |
| --- | --- | --- | --- | --- |
| four-shard bootstrap | 15 453 ms | 239 ms | **2 845 ms** | **239 ms** |
| four-shard capture | 17 341 ms | 2 977 ms | **5 079 ms** | **544 ms** |

Both changes stand, at 11.9x and 9.3x rather than 65x and 5.8x. The bootstrap's *after* figure is
the same in both profiles, which is the tell that it is no longer doing any work worth measuring
-- what is left is RPC and setup.

**The correction that matters is not the ratios, it is that debug flattered one conclusion and
would have misled the next.** `crc32c` was running at 2 GB/s because it was unoptimised, not
because it was taking a software path: the crate does use the AArch64 CRC32 instructions here
( `armsimd` is set for rustc >= 1.80, and the host advertises `crc` ). Had I not checked, the
filed item's first instruction -- check the build before writing GF(2) code -- would have sent the
next session to look for a missing target feature that was never missing.

### And then the item was worth doing anyway, for the other reason

In release, removing the `crc_hole` call entirely -- wrong, for measurement -- takes the capture
from 544 ms to 325. So 219 ms of it is hashing 4.28 GB of zeros, at about 19.6 GB/s, which agrees
with the recorded 16.0 GiB/s.

A fifth of a second is not what justifies changing it. What justifies it is that after this week
it is **the only term left that is proportional to what a database appears to hold** rather than
what it holds, and the apparent size is a whole mapping segment per shard. Measured at sixteen
shards, 17.2 GB apparent: **2 175 ms before, 1 194 ms after.** The saving is a second, and it
grows with the shard count while nothing else in a capture does any more.

### One line, and the oracle that makes it safe

`crc32c_combine( c, d, n )` is `shift( c, n ) ^ d`, the n-zero-bytes operator over GF(2). It is
already in this dependency, taken from zlib's reference implementation, so none of that arithmetic
is mine. CRC32C reports `R ^ !0` for its internal register and it is `R` the operator is linear
in, so the whole function is: take the inversion off, shift, put it back, with `d` zero because a
run of zeros contributes no message bits.

```rust
crc32c::crc32c_combine(checksum ^ u32::MAX, 0, length as usize) ^ u32::MAX
```

The old loop is kept, in the test, as the reference. `hashing_a_hole_agrees_with_hashing_its_zeros`
compares the two across twenty lengths chosen around where a shift-and-square walk goes wrong and
six checksums including 0 and `!0` -- the two an implementation that dropped an inversion could
still get right by accident. Dropping either `^ u32::MAX` makes it fail, along with the three
existing hole tests.

### A mistake worth recording about how I edited

The first attempt at this replaced a slice of the file between two anchors, and the closing anchor
-- a doc comment opening -- matched in the *test module* eight hundred lines below the intended
one. It deleted 1 612 lines, most of the restore path, and `cargo test` reported it as an
unbalanced delimiter in a test rather than as what it was.

The repair was to write `git show HEAD:...restore.rs` over that one file and re-apply the two
small edits by hand, which is a single-file write rather than `git checkout` or `git restore` --
those are forbidden here precisely because they reach the whole tree. The lesson is narrower than
"be careful": **a replacement bounded by two anchors is only as safe as the uniqueness of the
second one**, and an anchor that is a doc-comment opening is a poor choice because doc comments
repeat. Anchored single-string replacement with an asserted count of one, which is what the rest
of this session used, does not have this failure mode.

### Postscript, 2026-10-17 -- making a capture fast broke a scenario that was quietly timing it

The gate failed on `pitr_retention.py`, at `assert swept["deleted"] > 0`.

The scenario captures two base generations and then sweeps with a **one-second** retention
window, expecting generation 1 to go. A one-second window roots retention at the newest base
whose checkpoint is at least a second old -- so for generation 1 to be dropped, more than a
second of wall clock had to have passed since it was captured. That was reliably true only
because each capture was reading a gigabyte of holes per shard. With that gone the two
generations landed 482 ms apart, both were inside the window, and the pass correctly kept both.

Nothing was wrong with the reclamation. The scenario had an undeclared dependency on the
implementation being slow, and it had been a race since it was written -- one that a faster
machine would have found eventually. The sweep now uses a window of zero, which roots retention
at the newest base whatever the clock has done; `base_dedup.py` already roots the same way. The
alternative, waiting for generation 1 to age past a one-second window, means comparing the
harness clock against the server's commit clock, which `TESTING.md` says not to do.

Worth stating as a general thing, because this is the second time this week a performance change
has falsified something written down: **a test that passes because the code under it is slow is
a test with a hidden parameter**, and the parameter is not in the file. The two assertions either
side of this one -- a wide window keeps both roots, a narrow one keeps the newest -- are the
properties, and neither needed a clock.

## 2026-10-17 -- Putting the profile on the line that carries the number

Yesterday's correction was four measurements recorded as release numbers that were debug ones,
three to six times too slow. The entry explains what happened and the fix for those numbers. This
is the fix for the next four.

The runner printed `ok  base_dedup.py ( 13436 ms, 73 verb calls )`. Everything needed to
misread that is in the line, and everything needed to read it correctly is not. So the profile
now sits inside it: `ok  base_dedup.py ( 13436 ms debug, 73 verb calls )`, from
`cfg!( debug_assertions )`, on the failing line as well as the passing one.

**Not a banner at the top of the run, which was my first instinct and is the wrong shape.** What
travels out of a terminal into a journal entry is one line, cut from the middle of forty-four.
A banner is correct and absent exactly when it is needed. The rule generalizes: a label belongs
on the smallest thing someone will copy, not on the context they will leave behind.

Nothing parses this format -- `yesno-e2e/tests/scenarios.rs` prints its own line and deliberately
carries no duration, since a timing taken under `cargo test` is a timing of the gate's own
parallelism. `TESTING.md` now says to treat a `debug` figure as a ratio at best and never to
record one without saying so.

## 2026-10-17 -- The archive can say how long it has left before a lifecycle rule takes something live

Everything this week's integrity work added reports damage that has already
happened. `missing` is objects a retained base names and the store does not
hold; `damaged_bases` is what that cost in recovery points; the survey runs
with reclamation off so an archive nobody prunes still publishes both; the
exit code makes it a nightly check. All four fire **after** the object is
gone, and none of them is self-healing.

The hazard every one of them was built for is a bucket lifecycle rule keyed on
last-modified time, and content addressing is what makes that rule dangerous:
a slab a later base still contains is *named* rather than re-uploaded, so its
last-modified stops advancing while it stays live. That is written down in
`backup.md` and in the `missing` doc comment, and both of them then tell the
operator to watch for the aftermath.

### The reading that was already in hand

A pass takes one listing of the database prefix, and reachability from the
retained manifests already says which of those objects the archive needs. The
listing also carries each object's last-modified time, because an object-store
listing does. So the pass can report **the oldest object it is keeping**, and
that is exactly the number an expiry rule has to be set longer than.

It is free in the same sense `missing` is free: no extra round trip, one extra
field off a listing that was happening anyway. `GcPlan::oldest_live_object`,
the `oldest object still needed` line of `yesnoctl archive-plan`, the
`oldest_live=` field of the summary line the sidecar logs, and
`yesnod_archive_oldest_live_object_timestamp_seconds`.

### Four decisions in it, none of them obvious from the name

**It is not the oldest object in the bucket.** A healthy archive always holds
objects older than anything it needs -- superseded bases, spent WAL -- and
those are precisely what an expiry rule is welcome to take. A gauge read off
the listing alone would report one of them and tell an operator to lengthen a
rule that was doing its job. The test that pins this is
`the_oldest_object_kept_is_not_the_oldest_object_listed`: two objects older
than the answer, one about to be deleted and one unclassifiable, and deleting
the filter makes both it and the metrics test fail.

**Unrecognized keys are excluded although the pass does keep them.** It keeps
them out of caution rather than need. Somebody else's file lying in the prefix
since last year is not the archive's floor, and counting it would make the
number describe a thing no lifecycle rule on this data could damage.

**A timestamp, not an age.** An age gauge from a sidecar whose passes have
stopped keeps looking fresher than it is; a timestamp cannot. The alert is
`time()` minus the gauge against the operator's own retention setting, which
is a number this process has no way to know.

**Zero is withheld rather than published.** The gauge family is absent when
the pass kept nothing, for the same reason the other gauges are withheld until
a pass completes: a zero here reads as 1970, which is the most alarming value
the gauge can take, and it would page on an empty prefix.

### What it cannot see, and that is fine

Copying an archive resets every object's last-modified time, so a fresh
`rsync` or `aws s3 sync` reports a recent floor for slabs whose content has
not been rewritten in a year. That is not an error in the reading -- the
copy's objects really are young, and a rule on the destination really will
leave them alone for another window. It is worth stating in the doc comment
because the instinct is to read the number as the age of the *content*.

A pass halted by an unreadable manifest has an empty `delete`, so every
recognized object counts as kept and the floor it reports is as conservative
as the pass is. That is the right direction: a halted pass is not the moment
to claim a later floor than reachability can justify.

### The shape worth carrying

This is the third thing in a row that the same listing turned out to already
answer -- what is retained, what is absent, and now how long the absent one
has before it arrives. The general form: **a check that needs no new I/O is a
check whose cost argument is already settled**, so the only question left is
whether the answer is worth reporting. The reason to look for one is that the
expensive version of this reading -- a crawl that asks the store for every
object's age -- would have been declined on cost, and the question would have
stayed unanswered rather than being asked a cheaper way.

## 2026-10-18 -- "Is it there" was only half of the question the listing could answer

The integrity check asks whether every object a retained base names is in the
store. It has never asked whether what is there is the right length, and an
object that is present and short fails a restore exactly as completely as an
absent one -- later, in fact: the recovery point has been chosen and
everything before the short object fetched by the time the length disagrees.

The restore path has always known the rule. `download_slab_file` refuses a
slab whose bytes are not `extent.length`, and `download_base_file` refuses an
object that is not the length `object_layout` computes. Both messages were
already written. The survey had the other side of the comparison in hand and
was not making it: an object-store listing reports sizes, and a pass takes one
listing of the whole prefix.

So `GcPlan::wrong_length` is the same rule applied a day earlier, for nothing.
`yesnod_archive_wrong_length_objects`, a line in `yesnoctl archive-plan`, the
exit-code verdict, and the `damaged_bases` attribution, which now counts a
base that names a short object exactly as it counts one that names an absent
object -- the recovery point is gone either way.

### One rule, in one place

`restore::object_len` was extracted rather than reimplemented. Two spellings
of a length rule would be worse than either one: the survey would promise an
archive whole that the restore then refused, or the other way round, and the
disagreement would surface at the worst moment either way.

There really are two shapes to get right. A slab is `extent.length`. A file
stored whole is its own length when the object carries the holes, and its
extents' total when it does not, which is `sparse` deciding. Reading one
against the other would report every sparse archive as damaged or miss damage
in every pre-slab one. `a_sparse_object_is_measured_by_its_runs_and_not_by_
the_file` writes both numbers out as literals rather than deriving them from
the same helper the production path uses, because a shared derivation cannot
catch itself being wrong -- swapping `object_len` for `file.size` fails only
that test.

### The failure this actually catches

A PUT is atomic, so the store that wrote the archive does not serve half an
object it accepted. An interrupted `rsync` or `aws s3 sync` of the archive to
somewhere else does exactly that, and leaves an archive whose listing is
complete and whose keys are all where they should be.

Which is the same operation yesterday's entry had to carve an exception for:
copying an archive resets every object's last-modified time, so the floor
reported by `oldest_live_object` describes the copy. Both entries are about
the same event seen from two sides, and it is worth saying once: **a copied
archive is a different archive**, and the two readings that come free off a
listing are precisely the two a copy can falsify.

What this does not do is check the bytes. A length that agrees is not a
checksum, and the CRC the restore verifies is the authority there. It is not
free, so it is not here.

### The signature change, and what it bought in the fixtures

`gc::plan` took `&[String]` and now takes `&[Listed]` -- key, size and
last-modified, which is what a listing is. Eighteen call sites in the tests
moved with it, and the fixtures now have to state a size for every object they
list. That is stricter than it sounds in a useful way: a fixture that lists the
wrong number reports damage it did not mean to build, and the first run after
the change said so twice.

`oldest_live_object` also moved inside `plan`, which now has the listing it
needs. It had been filled in by the wrapper, so a caller of the pure function
got a half-populated plan back; `planned` still recomputes it after an
unreadable manifest clears the deletions, because clearing them widens what
the pass is keeping.

### Left for the next increment

The end-to-end verb surface reports `missing` and `damaged_bases` and does not
yet report this. Filed as `e2e-does-not-exercise-a-wrong-length-object`; the
premise is covered here by a test over a real `file://` store and the shipped
pass, and adding the verb means both gates, which is its own increment rather
than a tail on this one.

## 2026-10-18 -- Following the length check out to the end of the chain

The library half landed earlier today and left the end-to-end surface
reporting only presence. This finishes it, and the shape is the one
`archive_integrity.py` already argues for: both sides of the comparison are
derived by code, nothing forces the two derivations to agree, and an archive
the shipped uploader wrote is the only thing that can catch them drifting.

`srv_archive_shorten_slab` takes **one byte** off the lexicographically first
slab object. One byte rather than half of it, deliberately: a check comparing
against anything rounded -- a slab count, a count of whole windows -- would
pass a half-sized object about as often as it failed one, and would pass this
never. It is the same object `srv_archive_lose_slab` deletes, which is what
lets the scenario assert `lost == short` and makes the two reports comparable
rather than two unrelated runs. The scenario now walks whole, then short,
then absent, asserting `wrong_length` and `missing` move independently --
`"an absent object has no length"` is an assertion, not a comment.

### One thing the library change had left asymmetric

A restore meeting an absent object says what wanted it and points at
`yesnoctl archive-plan` for the rest of the damage. A restore meeting a short
one said two numbers and stopped. The operator is in the same position in
both cases -- a restore stops at the first object it cannot use, so the
message says nothing about how much else is wrong or which recovery points
survive -- so the pointer belongs in both, and `restore::wrong_length` now
carries it. The sentence still says which damage it met, because the next
move differs: a short object is usually an interrupted copy that can be
re-run, and an absent one has to be found somewhere else.

### A repeat of the editing mistake from 2026-10-16, caught the same way

Inserting the new restore test, I anchored on "the last doc-comment line
before the test function" and the walk stopped in the middle of an existing
doc comment, splicing the new test between "and the first two are" and
"known only here." It compiled and all thirty-one tests passed, because a
doc comment split across an inserted item is still two valid doc comments.

The October 16 entry's lesson was that a replacement bounded by two anchors
is only as safe as the uniqueness of the second. This is the adjacent one:
**a computed anchor is only as safe as the invariant it computes against**,
and "the doc comment ends where a line stops starting with `///`" is not an
invariant when the block you are walking back through is itself a run of
`///` lines. Reading the inserted region rather than trusting the green test
run is what caught it; the repair moved the test whole to after the function
that owned the comment.

## 2026-10-18 -- The third and fourth places that moved a gigabyte of holes, and why fixing one of them did nothing

Two sites were fixed on 2026-10-16: the replication snapshot sender and the
archive capture's uploader. Both read every byte of a 1 GiB-per-shard sparse
image to find out which parts were holes. The sweep stopped there, and it
should not have: the control plane's `FetchSnapshotFile` does the same thing,
and it is worse, because those bytes go on the wire. It serves
`yesnoctl basebackup` always, and the archive sidecar whenever the co-located
direct path is unavailable -- which is every remote sidecar.

Underneath it, the portable snapshot provider was copying each database file
with `tokio::io::copy`. That cost the apparent size **three** times: read
here, written there, and then kept, because what it produced was a fully
allocated file that every later reader of the snapshot paid for again.

### The measurement that makes the entry worth writing

Four shards, `basebackup.py`, release, three runs each:

| copy | wire | ms |
| --- | --- | --- |
| dense | dense | 11 979 / 13 581 / 13 946 |
| dense | **sparse** | 14 108 / 14 809 / 15 073 |
| **sparse** | dense | 3 294 |
| **sparse** | **sparse** | 796 / 804 / 805 |

**The second row is the finding.** Teaching the wire to skip holes, on its
own, changed nothing -- and not because the change was wrong. There were no
holes left to skip. The provider had filled them in one step earlier, so by
the time the file reached the streamer it really was four gigabytes of
allocated zeros and the streamer was right to send them all.

Measured one at a time, in the order they were written, the first change
looks like a mistake. It is not: it is half of one, and the half that cannot
be measured until the other half lands. Worth keeping as a general caution --
**an optimization that depends on an upstream property is unfalsifiable until
that property holds**, and the measurement will say "no effect" rather than
"not yet".

Together they are 13 500 ms to 800 ms, about seventeen times, on a database
holding sixty-four keys.

### The negotiation, because this one is a wire format

The replication change needed no negotiation: leader and follower ship
together. This one does not have that, since `yesnoctl` is a command an
operator runs and may be older than the daemon. So the hole-skipping is a
capability the **caller** declares -- `allow_sparse` on the request, beside
the `allow_direct_path` that was already there for the same kind of reason.
A client that does not set it is served every byte, exactly as before.

It also changes what a chunk means: offsets may now jump, so a receiver has
to place chunks rather than append them. Both receivers in this tree size the
file first and seek, and their continuity check became an ordering check --
chunks must not go backwards and must not overrun the file, which still
catches a server rewriting history mid-stream. The stream ends with an empty
marker chunk at the file's length, because the last byte of a sparse file can
be inside a hole that nothing sends, and a file that is nothing but holes
sends no data chunk at all.

### The guard that had to be rebuilt rather than kept

The old copy verified the byte count afterwards: `copied != source.size` was
how a file that had shrunk since its size was recorded got caught. A walk
that skips holes cannot use that test, and the failure is silent in the worst
direction -- a file that has lost its tail reports no further allocated runs,
which is indistinguishable from a file that ends in a hole, so the walk just
stops and publishes a snapshot quietly short of what its lease promises.
`read_exact` catches a file that shrank *inside* a reported run; a length
check after the loop catches the rest. Both are tested.

### Where the sweep stands now

Four sites found, four fixed: the replication sender, the archive uploader,
the control plane's file stream, and the portable provider's copy. The
remaining consumer of a whole image is the restore path, which already writes
holes as holes.

One thing measured and not improved: a capture-heavy scenario
( `base_dedup.py`, 1 600 ms ) is unchanged by the copy walk, because its cost
was never the reading. The all-zero filter already kept the *writes* sparse;
it was `tokio::io::copy` materializing the destination that cost, and that
scenario's captures do not go through it.

## 2026-10-18 -- A backup that moved 156 KiB reported 4 GiB, and nothing in the suite said the holes were skipped

Two gaps, one shape, closed together. Both follow directly from the previous
entry: once a base backup stopped moving the empty part of a shard image, the
number the report carried became wrong and the saving became unguarded.

### The report was measuring the wrong thing, and had been all along

`BaseBackupReport::bytes` is the sum of `metadata().len()` over the published
directory, taken by the walk that fsyncs it. A shard image is grown to a whole
1 GiB mapping segment when it is created, so four shards are four gibibytes
long whatever the database holds. Measured on `basebackup.py` -- four shards,
sixty-four keys:

| | |
| --- | --- |
| length | 4 294 980 552 ( 4.00 GiB ) |
| allocated | 159 744 ( 156 KiB ) |

The operator-facing completion line said `bytes=4294980552`. An operator
sizing a backup destination from it would provision four gibibytes for a
hundred and fifty-six kilobytes, off by a factor of **twenty-six thousand**.

This was always true of the length, but it was not always misleading: before
the sparse work the published copy really was fully allocated, so the one
number answered both questions. Skipping the holes split the two questions
apart and left the report answering only the one nobody asks. A number that
stops being right because something *else* got better is worth looking for
after any change like this -- the number itself does not change, so nothing
draws attention to it.

Both are now reported, neither in place of the other, because both are real:
the length is what a reader of the directory sees and what copying it without
hole detection costs -- `tar` without `-S`, a sequential archiver, a
destination filesystem with no support for holes -- and the allocated size is
what the target has actually been charged. The measurement rule lives in one
`pub(crate) fn occupancy` at the crate root, for the reason `ctx` lives there:
the base backup and the archive restore both need it, neither owns the other,
and the two reports have to mean the same thing by one reading of `stat`
rather than two. The restore's report gained the same pair; its module doc
already said the restored copy was "content-identical and differently
allocated", and that difference now has a number ( 2.00 GiB long, 6.02 MiB
allocated, on a two-shard archive ).

`st_blocks` counts 512-byte units by POSIX, whatever the filesystem's own
block size is. Two unit tests bracket the multiplier from both sides, because
4096 -- which `stat` prints right beside it as `IO Block` -- is the obvious
wrong guess and would over-report eightfold.

### Seventeen times, with no oracle

The other half. The previous entry measured the base backup from 13 500 ms to
800 ms and committed it with unit tests on each half: `copy_sparse` keeps the
content and drops the holes, and the control-plane stream arm does not send
the chunks a client can place itself. **Neither test composes.** `allow_sparse`
is a capability the *caller* declares, and the same change had to write
`allow_sparse: false` into four struct literals -- two tests and two e2e
callers that want the path and never the bytes. A receiver that stopped
setting it, or a provider that went back to a whole-file copy, keeps every
unit test green and costs the transfer its apparent size again. The only
symptom is the suite being slower, and nothing gates on wall clock.

So `basebackup.py` now asserts that the published directory is mostly holes,
which is the same argument `archive_integrity.py` makes about `missing`: the
unit tests share a derivation with the thing they check, and only the
composition catches a drift between the parts. The bound is a sixteenth --
nowhere near either the measured figure, which clears it by seventeen hundred,
or a dense regime, which misses it by sixteen. What is under test is that holes
are skipped at all, not how much a scenario happens to write, and a tight
bound would turn adding a key to the scenario into a failure about sparseness.
`allocated > 0` keeps it from passing by measuring nothing.

### Six sabotages, and the three that passed were the informative ones

| sabotage | basebackup.py | archive.py |
| --- | --- | --- |
| receiver sets `allow_sparse: false` | FAIL, 4 295 012 352 allocated, 8 325 ms | -- |
| `copy_sparse`'s extent probe always returns one whole run | **pass**, 3 990 ms | -- |
| ... and the all-zero chunk filter too | FAIL, 4 295 012 352 allocated, 11 112 ms | -- |
| restore's all-zero window filter defeated | -- | **pass** |
| restore materializes the interior gaps before each extent | -- | **pass** |
| restore materializes the whole image | -- | FAIL, 2 147 512 320 allocated |

A sabotage that does not fire is a result, not a failed attempt, and three of
these six mapped out which mechanism actually produces the observable.

**The copy skips a hole twice over**, and only the second skip is visible
here. Defeating the extent probe makes the provider *read* the whole image --
five times the wall clock -- while the all-zero chunk filter downstream keeps
the *output* just as sparse. The assertion cannot tell the two mechanisms
apart because they produce one observable. That is the previous entry's lesson
from the other side: there, two changes had to land before either could be
measured; here, two mechanisms both have to break before the measurement
moves. Either way the reading is not about the mechanism you are holding.

**On the restore side almost all of the difference is the trailing hole.** A
shard image carries its data near the front, so what holds the 2 GiB open is
`set_len` declaring the length and the extents then being placed at their
offsets -- not the window filter, and not the interior gaps, which are small.
Defeating the all-zero window filter changes nothing because a slab object
carries only its own runs and there is no zero left to filter. The comment in
`archive.py` says this, so the next reader knows what the assertion does and
does not pin.

### Where the numbers go

`docs/operations/backup.md` now says to size a destination against
`allocated`, gives the measured pair, and says when `bytes` is still the right
number to use. `docs/operations/restore.md` already had a section telling an
operator to `du` the running database; a completed restore now answers that
question itself.

## 2026-10-18 -- The third copy with no oracle, and the second time the probe turned out to be invisible

The previous entry gave the base backup and the archive restore an assertion
that their published directories are mostly holes. **The replication bootstrap
is the same shape and was left out**, which was an oversight rather than a
judgement: it was the *first* of the four sites fixed, on 2026-10-16, it is
the one with the largest measured saving ( 15.5 s to 0.24 s for four shards ),
and nothing in the suite looked at what it produced.

### What it costs to have no oracle here

A leader that went back to reading its whole image, or a follower that
appended instead of placing chunks at the offsets they carry, produces a
**correct replica**. Every assertion in `replication.py` passes: the three
keys are set-equal against the leader and against Python's own answer, the
cursors agree, the post-checkpoint key arrives. The only symptom is wall
clock, which this suite does not assert on, and a standby that takes fifteen
seconds per rebuild instead of a quarter of one.

Measured now, two shards:

| | |
| --- | --- |
| length | 2 147 498 216 ( 2.00 GiB ) |
| allocated | 90 112 ( 88 KiB ) |

The bound is a sixteenth again, which the measured figure clears by fifteen
hundred and a dense regime misses by sixteen.

### `disk_usage`, and why it is a harness verb rather than a report field

The base backup and the restore could be checked from their own reports,
because both return one. A bootstrap returns a replay offset, and the thing
worth asserting is a property of a directory on disk. So the harness gained
`disk_usage( name )`, which walks a directory in the scenario root recursively
and returns `{ bytes, allocated }` -- `du --apparent-size` and `du`, the two
numbers an operator already compares by hand.

It is deliberately general rather than a `repl_*` verb. Three paths in this
tree copy a shard image and all three now have somewhere to point it, and the
filesystem and EBS gates have the same question open ( see
`whether-a-snapshot-provider-other-than-portable-yields-a-sparse-backup-is-unmeasured` ).

It also bought a check that was not the point of adding it. `basebackup.py`
now compares the report's own `bytes` and `allocated` against a walk of the
**published** directory -- the report measures staging as it fsyncs it, this
reads the target after the rename, and they must agree. A figure taken before
the flush, or a walk that missed a file, shows up there and nowhere else.
They agree exactly.

### The same two-mechanism structure, at a third site

The previous entry found that defeating `copy_sparse`'s extent probe left the
output just as sparse, because the all-zero chunk filter downstream caught
what the probe stopped catching. **The replication sender does exactly the
same thing**, and the sabotage reproduces exactly the same way:

| sabotage | result |
| --- | --- |
| leader's `next_allocated` returns one whole run | **pass**, 358 ms to 2 787 ms |
| ... and the all-zero chunk test too | FAIL, 2 147 508 224 allocated, 5 070 ms |

So this is a property of how every hole-skipping path in this tree is built,
not a coincidence of one of them: each has a **probe**, which decides what to
read, and a **filter**, which decides what to send or write. Allocation sees
only the filter. The probe's effect is entirely in wall clock -- here 2 787 ms
against 358 ms, there five times -- and nothing gates on wall clock.

That is worth stating plainly because it bounds what these three assertions
are worth. They catch a path that stops *producing* holes. They do not catch a
path that stops *skipping the reading* of them, which on this measurement is
the larger half of the cost. A guard for that would have to be a counter of
bytes read, not a property of the output, and none of the three sites keeps
one.

### A claim from this morning, weakened

The previous commit's `sync_tree` doc said the measurement is taken after the
flush because "a hole that has only been declared by `set_len` and not yet
reconciled would otherwise be counted by whatever the page cache happened to
have allocated." Tested by moving the `stat` back before the `sync_all`:
**the two orders agree exactly** on ext4 here, 159 744 either way.

The ordering is still right -- a filesystem with delayed allocation need not
have decided a block count until writeback -- but it is defensive rather than
established, and the comment asserted it as though it had been checked. It now
says which it is. A reason given for a line of code is a claim like any other,
and writing it in the same breath as the code is exactly when it does not get
tested.

## 2026-10-18 -- The counter the previous entry said was missing, and the probe that was not invisible after all

The entry above closed with a limit rather than a fix: the three sparseness
assertions catch a path that stops *producing* holes and not one that stops
*skipping the reading* of them, "and a guard for that would have to be a
counter of bytes read, not a property of the output, and none of the three
sites keeps one." This is that counter.

`yesno_server::sparse::snapshot_bytes_read()` is a process-wide monotone total
of bytes read off disk to serve a base snapshot, incremented at the three
places that do the reading: the portable provider's `copy_sparse`, the
replication leader's `stream_base_snapshot`, and the control plane's
`FetchSnapshotFile` task. It renders on the leader's `/metrics` as
`yesnod_snapshot_bytes_read_total`, and the harness exposes it to scenarios as
a no-handle verb `snapshot_bytes_read()`.

Process-wide rather than threaded through, and the reason is worth recording
because it was the only real design question here. The three callers have no
object in common: one is a free function inside a trait impl, one a free
`async fn`, one a task spawned over a channel. Carrying a handle to all three
is three signature changes to deliver one addition, and the consumer -- a
Prometheus counter -- is process-wide anyway. The cost is that the figure is
shared by every server the harness runs in its own process, so **a scenario
must bracket an operation and assert on the difference.** The unit test in
`sparse.rs` does the same thing for the same reason and says so, which makes
it the smallest statement of the discipline.

### What it measures

| | apparent | allocated | read |
| --- | --- | --- | --- |
| base backup, 4 shards | 4 294 980 552 | 159 744 | 288 640 |
| follower bootstrap, 2 shards | 2 147 498 216 | 90 112 | 73 728 |

The backup reads about twice what it publishes, which is right and is the
thing the single-number version of this would have hidden: two paths read on
that one operation, because the provider copies each image into the lease
directory and the stream then reads the copy.

### The sabotage, and the correction it forced

Blinding `next_allocated` -- returning the whole remainder, changing nothing
else -- and running the two scenarios:

| | allocated | bytes read | wall |
| --- | --- | --- | --- |
| bootstrap, honest | 90 112 | 73 728 | 0.36 s |
| bootstrap, probe blind | 7 356 416 | 2 147 483 648 | 7.9 s |
| backup, provider's probe blind | 12 611 584 | 4 307 576 704 | 15.3 s |
| backup, every probe blind | 4 295 012 352 | -- | 27.3 s |

The first three rows are the entry above vindicated: allocation rose, stayed
well inside the sixteenth the scenarios bound it at, and the existing
assertions passed. The bytes read rose to the whole apparent length and the
new assertions failed. That is the guard doing exactly the job the previous
entry specified for it.

**The fourth row is the correction.** The previous entry's generalization --
every hole-skipping path has a probe whose effect is invisible to allocation
-- is not true of the control-plane stream. That stream has no all-zero filter
at all; it sends every chunk it reads. So blinding its probe does make the
published directory dense, 4.29 GiB allocated, and the *existing* assertion
catches it. The probe that is invisible on the base-backup path is the
provider's, and only the provider's, because `copy_sparse` keeps dropping
all-zero chunks and hands the stream a staged copy that is as sparse as ever.

The earlier measurement was not wrong, it was narrower than the sentence
written around it: the sabotage that produced it was applied to `copy_sparse`,
and the claim generalized to "the probe" as though there were one. Three
comments had inherited that wording -- `basebackup.py`'s, and both of the new
ones -- and all three now name which probe and say what the other one does.
The pattern is the same one as yesterday's weakened `sync_tree` doc: a
generalization written in the same breath as the measurement that suggested
it, with nothing between them to test it.

### What is still unguarded

The archive capture's slab uploader probes the same way and is counted
nowhere. It is filed as
`the-archive-capture-is-the-one-hole-skipping-path-with-no-bytes-read-counter`
rather than folded in here, because it runs in the sidecar process when a
sidecar is deployed, so its reads would never reach the daemon's `/metrics`,
and because an archive capture is not a base snapshot. The shape to copy is
`ArchiveMetrics`, not this counter.

## 2026-10-18 -- The fourth copy, and the sabotage that left the archive identical to the byte

The entry above filed the archive capture as the one hole-skipping path still
counted nowhere. This closes it, the same day, because the shape was already
decided and the only open question was where the number should surface.

`yesno_server_utils::archive::base_bytes_read()` is the counter, incremented
in the slab uploader at the `fill` that reads a window. It renders on the
sidecar's own family as `yesnod_archive_base_bytes_read_total` -- not on the
daemon's, for the two reasons the TODO gave: a capture runs in the sidecar
process when a sidecar is deployed, so its reads would never reach the
daemon's `/metrics`, and an archive capture is not a base snapshot. The
harness reads it through `archive_bytes_read()`, beside `snapshot_bytes_read`.

`note_base_read` is private and `note_snapshot_read` was narrowed from `pub`
to `pub(crate)` in the same change. Neither has a caller outside its crate and
R1 turns a `pub fn` into a promise; the previous commit made one of them public
for no reason, which is the mistake `stats.rs` is the standing precedent for.

### What it measures, and the sabotage

`archive.py`, two shards and three ordinals, bracketing the first capture:

| | base_object_bytes | slab_objects | bytes read | wall |
| --- | --- | --- | --- | --- |
| honest | 6 299 648 | 4 | 6 299 648 | 1.8 s |
| probe blind | 6 299 648 | 4 | 2 147 491 840 | 8.9 s |

**The archive is identical to the byte.** Every object, every extent, every
checksum, the object count and the stored total all come back the same, the
existing `base_object_bytes * 64 < base_apparent_bytes` assertion passes, and
the only two things that move are this counter and the clock. That is a
stronger demonstration than either of the two taken earlier today: on the
bootstrap and on the backup's provider half the allocation at least shifted,
far enough to be visible but not far enough to cross the bound. Here there is
nothing in the output to shift, because the uploader's second filter -- the
all-zero window test -- decides the entire content of the archive on its own.

The honest figures being *equal* rather than merely close is worth a note: it
says every window this capture read carried something, so nothing was read and
then discarded. `archive.py` asserts `read >= base_object_bytes` as a
cross-check and says why it is an inequality -- an allocated-but-zero window
is read and stored as nothing, and a slab the active base already holds is
read, hashed and not uploaded.

### Where this leaves the four paths

Every hole-skipping copy in the tree now has both halves asserted: what it
produces, and what it read to produce it.

| path | output oracle | read oracle |
| --- | --- | --- |
| base backup | `basebackup.py`, allocated | `basebackup.py`, `snapshot_bytes_read` |
| follower bootstrap | `replication.py`, allocated | `replication.py`, `snapshot_bytes_read` |
| archive restore | `archive.py`, allocated | none; a restore writes rather than reads |
| archive capture | `archive.py`, object bytes | `archive.py`, `archive_bytes_read` |

The restore row is not an omission. It places extents into a file it sized
first; there is no probe on that path to go blind, which is why the earlier
sabotage of its all-zero window filter was the one that did fire.

## 2026-10-18 -- Three of the four snapshot providers measured, and all three keep the holes

Filed this morning as `whether-a-snapshot-provider-other-than-portable-yields-a-sparse-backup-is-unmeasured`, on the grounds that
`basebackup.py` asserts the published directory is mostly holes and runs
against the **portable** provider -- the only one whose copy this tree wrote.
The others do not copy at all: they snapshot and lease the image in place, so
what the daemon probes with `SEEK_DATA` is whatever the snapshot presents, and
that is a property of btrfs, of ZFS and of the device-mapper, not of us.

The Docker filesystem gate turned out to be runnable here ( `/dev/kvm`
present ), so it was measured rather than left filed. One shard holding a few
kilobytes, apparent 1 073 750 552 bytes in every arm:

| provider | allocated | ratio |
| --- | --- | --- |
| btrfs | 40 960 | 26 000 |
| LVM | 40 960 | 26 000 |
| ZFS | 282 624 | 3 800 |

All three preserve the holes, and each arm now bounds its backup at a
sixteenth of its apparent length.

Two things in that table are worth keeping rather than just the verdict.

**btrfs and LVM agree to the byte, and for different reasons.** btrfs shares
unwritten extents with the snapshot; LVM snapshots a block device, so the
filesystem mounted off the snapshot is the same image with the same extent map
and a hole was never allocated to begin with. Two mechanisms, one figure. The
LVM arm is therefore the one most likely to behave and was still worth
asserting, because nothing else in that file would notice it going dense: the
restored database would be correct and cost a gibibyte per shard.

**ZFS allocates about seven times as much for the same content**, and that is
the destination's record granularity rather than a hole-skipping failure --
the stream sent the same data. It is recorded because it is exactly the kind
of figure a later session would otherwise read as a regression. It is also why
all three bounds are a sixteenth: a bound tight enough to be interesting on
btrfs would fail on ZFS for a reason that has nothing to do with the property
under test.

The EBS arms remain unmeasured and the item is narrowed to them. They need a
deployed fixture, and `aws_basebackup` already returns `allocated`, so when
that fixture runs it is one line.

### What this closes

With this, every path that moves a shard image has an oracle for both halves
of what it was taught to skip, and every local snapshot provider has one for
the half that is a property of the filesystem underneath it rather than of
this tree.

## 2026-10-19 — Prefix-bounded lanes, exact target batches, and the version comment that was wrong about its own reader

Implementation of the haiiie handoff at
`/home/moriyoshi/src/haiiie/.agents-workspace/tmp/scaled12-prefix-current-20261019/HANDOFF.txt`:
a prefix-bounded `KeyLanes` acquisition, and held batched reads at exact target
prefixes, wired core -> `Session` -> yesnod -> official client. Three findings
are worth keeping; the rest is in the code's own comments.

### The window is a planner parameter, because the alternative gives back what batching bought

`KeyStream::build_plans` hoists one memtable acquisition and one
`published_nodes` reader per shard out of the per-key loop, and drives **one**
cursor per shard over that shard's distinct keys in ascending order, resuming
inside the leaf it already holds. A bounded acquisition implemented the
obvious way -- plan each key over its own window -- gives all of that back, and
on a wide batch that setup *is* the saving.

So the window is a parameter to the batched planner rather than a second
planner. It moves the `ChunkKey` endpoints the cursor is aimed at and nothing
else: a narrowed interval is still inside its key's, and the keys are still
ascending, so the ascending-resume property the sharing rests on survives
untouched.

Measured as a structural check rather than a timing: a sabotage that leaves
the planning narrowed but aims the cursor at the whole key fails
`a_window_yields_exactly_the_blocks_inside_it` and
`a_window_agrees_with_the_unbounded_scan_on_the_overlap`, and nothing else in
the suite notices. That second test is the one that matters -- it asserts the
bounded handle agrees with the unbounded one on the blocks they share, so a
window may drop a block and may never alter one.

The unbounded entry points were **deleted** rather than kept beside the ranged
ones. `KeyStream::batch` and `build_plans` had become one-line forwards to
`batch_in_prefix_range` and `build_plans_range`, which is a second name for
the same thing and a second place to look; `0 .. PREFIX_EXCLUSIVE_END` is now
how the unbounded callers spell themselves. `PREFIX_EXCLUSIVE_END` became
`pub` and is re-exported, because a bounded reader is unusable without the one
value its upper endpoint may legally take and the alternative is every caller
writing `1 << 48` and being right by coincidence.

### One shared forward position, and why the handle keeps a single mark

`KeyLanes` now carries `last`, the highest prefix it has emitted **or been
asked for**, and both ways of moving update it: `advance` walks to the next
block any lane holds, `seek_block` jumps to a named one.

A handle with a separate mark per mode would let a caller interleave the two
and read a prefix twice, or read one it had already passed and get an empty
block that is indistinguishable from genuine absence. One mark makes mixing
legal and monotone instead of forbidden and unchecked. The sabotage is a
one-line deletion -- `advance` not updating `last` -- and
`sequential_and_target_moves_share_one_position` is the only test that fails.

Two rules follow and are enforced at the engine rather than at a transport:

* **Caller input leaves the handle untouched.** A target outside the window, at
  or behind the position, a non-ascending batch, an empty batch: refused with
  the position, the open block and its payloads intact. `check_targets`
  validates the **whole** batch before `seek_block` runs on any of it, so a
  batch whose fourth target is backwards costs nothing rather than leaving the
  handle three blocks further on with no way back.
* **Operational failure poisons.** A failed seek or payload read cannot be
  undone, so the handle is poisoned and the partial containers released, for
  the reason `advance` already had: a partly populated block is a plausible
  wrong answer.

Batch *size* is deliberately not checked in the engine. That is a property of
a transport's advertised limits and `KeyLanes` has no transport; checking it
where the limit was advertised is also what keeps the refusal attributable to
the number the peer was told.

### The channel's version comment was wrong about its own reader, and it decided the compatibility question

`ipc::VERSION`'s rationale said a new *kind* needs no bump, because "an old
server faults on one it does not know, which is a clean refusal".

**It is not a refusal.** The kind byte is resolved inside `Frame::decode`, so
an unknown one fails as `IpcError::UnknownKind` rather than becoming a frame.
`read_frame` turns every decode error except `Truncated` into
`io::ErrorKind::InvalidData`, and both `serve_blocking` and the client
propagate that out of their read loops with `?`. There is no resynchronisation
point, because the length that would let a reader skip the body is in the frame
it just rejected. The connection dies, and with it every snapshot and lane
handle on it.

That is what settled requirement 5. A peer cannot ask whether a server
supports a kind: probing costs the pinned snapshot it was probing on behalf
of, which is worse than not having the feature. The alternatives were weighed
and rejected in the comment itself -- optional trailing fields are the same
connection death moved to a known kind, since `decode` refuses trailing bytes
by design; a greeting capability bitmap *is* a greeting shape change, which is
the case the bump already existed for.

So `VERSION` is 4, the comment's rule now reads "or a kind is added", and the
paragraph recording why the old one was false is in the file. Client and
server are built from one tree, so lockstep costs nothing a rolling deployment
would notice, and what it rules out is a silent half-support: the mismatch
surfaces at the greeting, before a snapshot exists to lose.

### The wire, and the one place the new batch is the opposite of the old one

Two kinds: `LanesAcquireRange { snapshot, keys, lo, hi }` answered by the
existing `LanesAcquired`, and `BlockSeekMany { lanes, prefixes }` answered by
the existing `Blocks` or `BlocksInline`. No response frame changed shape.

`BlockAdvanceMany` returning fewer blocks than asked for means the scan ended.
**`BlockSeekMany` never returns fewer.** A target no lane holds comes back as a
block with every lane absent, and so does a target past the last stored chunk,
because a caller tiling N lanes over M targets needs M answers positionally --
dropping the empty ones would shift the rest onto the wrong targets, silently.
A batch longer than the advertised `max_blocks` is therefore a **fault, not a
truncated reply**: truncating drops targets, and a dropped target is
indistinguishable from an absent one, which is a legitimate answer this request
must also be able to give.

The batch limit is `max_blocks` itself rather than a bound of its own, which is
what makes it right in both transports without a second number. With an arena
that is exactly how many sub-slots the handle's slice was sized for; inline,
`Session::with_arena` already clamped the same figure down from
`MAX_INLINE_PAYLOAD`. One number, because both were derived from the same
capacity.

A consequence worth stating rather than discovering: a window dense in holes
costs **more** frames this way than a sequential walk over the same range,
because the walk skips what is not there and this does not. Targets are for a
caller that expects its prefixes to be sparse within the window.

yesnod needed no change at all. `serve_locked` reads a frame and calls
`Session::handle`; the `Session` is the only dispatcher, so the wiring is
structural. That is worth recording as a property of the design rather than as
an absence of work.

### What the tests cover, and the one thing they do not

Core: eleven tests on windows and targets, four of which were confirmed by
sabotage ( cursor aimed at the whole key; whole-batch validation reduced to
its first element; `advance` not sharing the position; an all-absent target
dropped rather than returned ).

`Session`: thirteen frame-level tests, including that an illegal window is an
`InvalidArgument` rather than an `Internal` -- `status_from_core` maps
`CodecError::Invariant` to `Internal`, which is right for an engine fault and
wrong for a batch the peer composed, so caller-input rules are asked *before*
construction through `KeyLanes::check_prefix_range`, one implementation with
two callers rather than a rule written twice.

Separate process, through the **official client**, served both ways from one
binary: `--targets` on `yesno-channel-peer`. Nothing in the tree drove that
client across a process boundary before this; every other client test shares an
address space with its server. The arena and inline arms assert identical
stdout, and a third test compares them against *each other* rather than against
a constant, which is the assertion the first two cannot make -- a change
breaking both the same way would need the constant edited.

**Not covered: operational poisoning above the engine.** There is no way to
inject a seek or read failure through `Session::handle`, so the poisoning path
is tested at the core layer, where `poison()` is public and can be called, and
the `Session` only propagates. That gap predates this change -- nothing covered
it for `advance` either -- and it is filed rather than papered over.

## 2026-10-19 — Addendum: the empty-window early return is load-bearing twice, and a test says so

A fifth sabotage on the prefix-bounded work above, run after both gates, because
the comment it justifies made a claim I had reasoned to rather than measured.

`key_bounds` packs `lo` unconditionally with `ChunkKey::new`, which masks
`PREFIX_EXCLUSIVE_END` to zero. That is sound only because
`check_prefix_range` admits `lo <= hi <= PREFIX_EXCLUSIVE_END`, so `lo` reaches
the exclusive end only when `hi` is there too -- and both planners return on
`lo == hi` **before** calling `key_bounds`. The early return therefore does two
jobs: it produces the empty plan, and it is what keeps the packing exact.

I wrote that argument into the comment and asserted a test would catch the
return being moved below the call. Measured rather than left as reasoning:
moving it there makes `END..END` plan `[prefix 0, range_end)`, which is the
whole key, and `an_empty_window_still_pins_the_snapshot` is the **only** failure
out of 149 `db::` tests. The comment now names that test rather than claiming
the breakage would be silent, which was the wording's original and wrong
implication.

Worth keeping because the hazard is invisible at the call site: `key_bounds`
handles `hi == PREFIX_EXCLUSIVE_END` explicitly and conspicuously, so a reader
naturally concludes `lo` was simply forgotten. It was not, and the reason lives
ten lines away in a different function.

## 2026-10-20 — The untested half of poisoning was hiding a wrong status, and the test that found it

Yesterday's prefix-bounded lanes work shipped with one gap filed rather than
closed: `KeyLanes` poisons itself when a seek or a payload read fails, the
`Session` turns that into a fault and keeps the dead handle, and **nothing above
the engine asserted any of it**. The entry
`lane-handle-poisoning-is-untested-above-the-engine` listed four things a closure
would have to show. Writing the first of them failed immediately, and not
because the test was wrong.

### The defect

`block_seek_many` validated in this order: batch size against `max_blocks`, then
the handle exists, then `KeyLanes::check_targets( prefixes )`. The third refuses
a batch that is empty, non-ascending, outside the window or behind the position
-- all of which are the peer's input -- and it also refuses a **poisoned**
handle, with the same `CodecError::Invariant`. The method mapped the whole arm to
`Status::InvalidArgument`, with a comment explaining, correctly, why a bad batch
must not be reported as `Internal`.

So a peer whose handle had just died of an engine failure was told that its own
input was wrong. It is the exact inversion of the distinction the method is
written around, on the path where it matters most: `InvalidArgument` invites a
peer to fix its request and retry, and every retry on that handle fails the same
way forever.

`block_advance` and `block_advance_many` were right, and right by accident of
shape rather than by care -- they reach the poisoned state through
`KeyLanes::advance`, whose `Err` goes through `status_from_core`, which calls an
`Invariant` internal. Three paths, one handle, two answers.

Fixed by asking `KeyLanes::poisoned()` before `check_targets` and faulting
`Internal`, so all three agree. `check_targets` now carries a rustdoc paragraph
saying that it refuses poisoning too, that its error cannot say whose fault it
is, and that a caller reporting statuses must ask `poisoned()` first. The type
has one error for a broken invariant and no notion of blame; that is a reasonable
thing for a core type to be, but it is a trap for every transport, and the next
one deserves to be warned at the call site rather than to find out from a peer.

### Where the tests went, and the public method they did not need

Four tests, in `yesno-plugin/src/channel.rs`'s own `mod tests` rather than in
`tests/channel_session.rs` where the other fifty protocol tests live:

- `a_poisoned_handle_faults_a_target_batch_as_an_engine_failure` -- the
  regression test, with a batch that is deliberately legal in every respect so
  the status can only be about the handle.
- `a_poisoned_handle_refuses_every_later_read` -- all three read paths answer
  `Internal`, and `BlockRelease` still answers `Done`, because a faulted peer
  must be able to say it is finished with the payloads.
- `poisoning_drops_the_block_the_peer_was_reading` -- the handle holds no
  containers afterwards, so the `Session` keeps no second copy of its own. The
  arena bytes are explicitly not claimed: with a shared region the last block's
  payloads are in the peer's mapping and poisoning cannot erase them. What ends
  that lend is the response, and the response is a fault.
- `releasing_a_poisoned_handle_returns_its_arena_slot` -- and returns *that*
  slot, asserted by offset, because a slot freed but mis-indexed would succeed
  and overlap a live handle while a leaked one would merely refuse.

They live in `src/` because the only thing they need that the protocol cannot
give is the poisoning itself, and `Session::handle` has no frame that poisons a
handle and must not grow one: poisoning is what an operational failure does. One
line reaching the private handle map inside the crate was preferred to a
`#[doc( hidden )] pub fn poison_for_test` on `Session`, which would have put the
tests beside their siblings at the cost of a public method whose only purpose is
to break a handle. `Arena::write_at_for_test` is the precedent for the other
choice and was weighed; the difference is that an arena write has no private
route at all from an integration test, while this does.

### Sabotage

Three, each restored by `cp` from a scratchpad copy:

1. The new `poisoned()` check removed -- `a_poisoned_handle_faults_a_target_batch_as_an_engine_failure`
   and `a_poisoned_handle_refuses_every_later_read` both fail, reporting status 1
   where 2 was expected. This is the defect as it shipped.
2. `self.slots[ h.index ] = false` dropped from `lanes_release` -- the slot test
   fails with `Fault { status: 1, message: "no free arena slot" }`, which is
   precisely the second-order fault its doc comment describes: the peer is told
   about a limit instead of about the engine.
3. ( Not re-run ) poisoning not clearing containers is already covered at the
   core layer by `a_poisoned_handle_refuses_every_later_advance`.

### What is still not tested, stated plainly

These tests start from a poisoned handle. **No test above `yesno-core` makes a
real engine read fail**, so the transition itself -- a seek or a payload read
returning `Err` under a live snapshot -- is exercised nowhere outside the core's
own direct `poison()` calls. The TODO entry stays open for that half, narrowed to
it, with one lever recorded for whoever takes it: `container::codec::decode` is a
fuzz target by contract, so corrupting a stored container yields `Err` rather
than a panic. What is missing is a way to find those bytes without
checkpoint-format knowledge, and `Host` holds a concrete `Arc<Db>` with no trait
seam to substitute a failing store.

### The general point

The gap was filed honestly and the filing was not enough. A contract asserted on
one side of an interface and merely documented on the other is not half-tested;
it is untested where it is consumed, and the two sides had already drifted within
a day of being written -- by the author, in one file, with the reason for the
distinction in a comment ten lines above the line that broke it.

## 2026-10-20 — A real checksum failure, and the half of the contract that was only documented

The morning's entry fixed a status and left half of
`lane-handle-poisoning-is-untested-above-the-engine` open: those tests start
*from* a poisoned handle, reached through the private handle map, so no real
engine failure drove the transition anywhere above `yesno-core`. The entry
listed two candidate seams, both unattractive -- a `Db` whose store errors on
demand, which is test-only machinery inside a production type, or corrupting a
checkpointed shard, described there as "real but slow and platform-sensitive".

**Neither was needed, and the second was neither slow nor hard.** The lever was
already in the tree and was recorded in `db/store.rs` on 2026-09-14: all three
stored families are content-checked on first touch. `SegmentedMmap::verify_once`
recomputes the packed page's CRC, the standalone extent's trailer CRC and, in
`NodeReader::node`, the index node's, once per faulted region. So a single
flipped byte in a stored payload comes back as

```
Invariant( "extent payload fails its stored checksum" )
```

from the read that first touches it -- which is exactly an operational failure
midway through a lane advance, arriving through the ordinary read path with
nothing mocked and no seam added anywhere.

### Finding the bytes without parsing the format

The obstacle the morning's entry recorded was locating a chunk's payload in the
file. The fixture sidesteps it by **marking** the chunk it intends to damage:
chunk 5 of key 10 gets every other value, so the container is a bitmap whose
words are all `0x5555_5555_5555_5555`, and its payload is a run of `0x55`
thousands of bytes long. A scan for a run of 2048 finds it without knowing
anything about the allocator, and the middle of the run is damaged so the byte
is certainly inside the payload rather than at an edge. The shard is a sparse
gigabyte, so the scan reads a megabyte at a time and stops at the first run; the
hit is around 2 MB in and both tests together run in 0.11 s.

A probe under `.agents-workspace/tmp/` established the whole chain before any
test was written, and was deleted afterwards. It took one attempt.

### What the tests now assert, end to end

`a_failed_read_poisons_the_handle_and_the_peer_is_told_it_was_the_engine`: an
intact first block, one flipped byte, then the advance that reaches chunk 5
faults `Internal`; every later request faults `Internal` too, **including a
target batch that is legal in every respect** -- which is the case that was
reported as `InvalidArgument` until this morning, now proven through a real
failure rather than a simulated one; `BlockRelease` still answers `Done`; and
`LanesRelease` gives the arena slot back for reuse.

`a_poisoned_handle_does_not_take_the_session_with_it`: a second handle over the
same snapshot, which has not reached the damage, is served normally, and the
session still opens snapshots. Poisoning is deliberately coarse -- a whole
handle dies for one lane's failure -- and this pins how coarse.

Both live in `yesno-plugin/tests/channel_session.rs` beside the other fifty
protocol tests, because unlike the morning's four they need nothing the protocol
cannot give.

### Vacuity check

Replacing the flip with a write of the same byte makes both tests fail at
`fault_status` -- "expected a fault, got Block". The failure is caused by the
damage and not by anything incidental to the fixture.

### What this cost, against what it was expected to cost

The entry had this filed as a design question needing a seam. It was a
twenty-line fixture and a byte. The reason it looked harder than it was is worth
keeping: the capability that made it easy -- per-region content checks on first
touch -- was built for a different purpose entirely, to close
`stored-page-crcs-are-not-verified`, and nothing connected it to the question of
how a test might make a read fail. **A durable check against corruption is also
a durable way to inject it**, and that is now written down where the next person
asking "how do I make the engine fail for real" will find it.

### The assumption, stated

A write through the file must be visible through the mapping the snapshot
holds. True on Linux, which these tests already require for the memfd arena. On
a platform where it is not, these two tests would fail rather than pass
silently, which is the right way round.

## 2026-10-20 — Auditing the rest of the fault surface for the defect that turned up twice

Two defects in one day had the same shape: a contract asserted on one side of an
interface and only documented on the other, with the attribution of a fault
getting it wrong. That is a class, not a coincidence, so the rest of the
channel's fault surface was read against it -- every `Self::fault` site in
`yesno-plugin/src/channel.rs`, asking of each whether its status names the right
party and whether anything asserts it.

### One more defect, on the write path

`chunk_put` decodes each peer-supplied container before staging anything:

```rust
match yesno_core::container::codec::decode( kind, &bytes, w.card ) {
    Err( e ) => return Self::fault(
        status_from_core( &e ),
        &format!( "chunk {i}: the payload is not a {kind:?} container" ),
    ),
```

**Every input to that decode is the peer's** -- the kind, the cardinality and the
bytes -- and the decoder is a fuzz target by contract, so every error it returns
is a statement about those three. `status_from_core` sends `BadLength`,
`BadCardinality`, `BadRunCount` and `OutOfBounds` all to `Status::Internal`, so a
peer that sent a malformed payload was told its request was fine and the server
was broken. The message beside it said the opposite in the same breath.

Fixed to `InvalidArgument`, with the decoder's own text appended -- it names
which rule failed, and a peer can only fix what it is told.

**Why it survived.** `a_non_ascending_array_payload_is_an_error_not_a_panic`
covers this path and matches `Frame::Fault { .. }`, without the status. Its
neighbour `a_follower_refuses_a_chunk_write` does assert the status. The
behaviour was asserted; the attribution was not -- the same gap as the lane
handle, in a test rather than in a comment.
`a_malformed_chunk_payload_is_the_peers_error_not_an_internal_one` now covers
four shapes: a payload shorter than its cardinality, a zero cardinality, a
bitmap that is not a whole bitmap, and a descending array.

### Two paths read, probed, and found already right

**The pushed-down expression path.** `yesno-eval` returns
`CodecError::Invariant` for several things that are plainly properties of the
peer's expression -- `"index is at or above the vector's arity"`, `"a fold over
an empty vector has no value"`, `"modulus is zero"`, division by zero -- and
those would reach a peer through `with_snapshot` and `status_from_core` as
`Internal`. **They are not reachable from a decodable `SetExpr`.** Probed, not
reasoned: `At( List[ Key( 10 ), Key( 20 ) ], 7 )` comes back
`InvalidArgument: "this is not a decodable set expression: index is at or above
the vector's arity"`, and `Fold( List[], Or )` comes back
`InvalidArgument: "... vector has no elements"`. `yesno-wire`'s decoder
validates arity and indices rather than only structure, so the attribution is
settled before evaluation begins, and `decode_pushed_down` already carries the
reasoning in its rustdoc: "`InvalidArgument` for a malformed expression rather
than `Internal`. It is the peer's bytes that are wrong." That paragraph is why
this path was right and the chunk path was not.

Division and modulus live in `BigExpr`, which `SetExpr` does not embed, so they
are out of reach of this frame entirely.

**The dispatch catch-all.** `handle`'s final arm faults `Internal` for an
unhandled request kind, which reads like a mis-attribution and is not:
`handle` rejects any frame whose kind is not a request with `InvalidArgument` as
its first act, so the arm is reachable only if this file forgot one of its own
request kinds. `Internal` is then exactly right.

### What to carry away

The audit was worth running and the ratio is the finding: three paths examined,
one wrong. The one that was wrong had no reasoning recorded at its call site,
and both that were right had it -- `decode_pushed_down` in prose, the catch-all
in a comment naming the check that makes it unreachable. **A status is a claim
about whose fault something is, and that claim is not checkable by reading the
line it is on.** Where the reasoning was written down it was also correct; where
it was absent, `status_from_core` had been reached for because it was there.

## 2026-10-21 — The same audit on the Flight surface, where a fix had stopped at the path it was found on

Yesterday's audit of `yesno-plugin`'s fault surface found one defect in three
paths. The same question asked of `yesno-flight` -- does this status name the
right party, and does anything assert it -- found something different and worse:
not a status reasoned about wrongly, but a **correct mapping that exists and is
bypassed**.

### `engine_status` was written for this and four sites did not call it

`yesno-flight/src/lib.rs` has `engine_status`, which maps `ReadOnlyReplica` to
`failed_precondition`, `VersionReclaimed` to `failed_precondition` with "call
GetFlightInfo again", `VersionNotVisible` to `invalid_argument` with "a ticket is
only valid against the server that minted it", and `SnapshotTooOld` to `aborted`
with "retry at a fresh snapshot; a long scan can resume from the key named here".
Each arm carries a paragraph about why that code and not another. It is one of
the more carefully reasoned functions in the tree.

Four call sites handed it nothing and wrote `Status::internal( e.to_string() )`
instead:

- `get_flight_info`, the `Request2::Key` arm -- `snap.cardinality( key )`.
- `get_flight_info`, the `Request2::Expr` arm -- `expr::cardinality( set, &snap )`.
- `list_flights` -- `db.snapshot()` and `snap.keys()`.

In `get_flight_info` the effect is visible in six lines of source:
`snapshot_at( version )` is mapped through `engine_status`, and the count two
lines below it is not. A client whose pushed-down `count(*)` was cut short by the
space-amplification bound received `INTERNAL` and a debug string where the
function three lines up would have given it `ABORTED` and the key to resume from.

**And this exact bug has a fix and a post-mortem already, in the same file.** The
comment above the `do_get` stream says the read path "used to be
`ExternalError( Box::new( e ) )` in and `Status::internal( e.to_string() )` out,
and the pair silently collapsed **every** read-path failure to `Internal`", that
a client switching on `code()` "saw one value for a stale ticket, an evicted
snapshot and a genuine server fault alike, and the first two are things it can
act on", and -- the sentence that matters -- "Found while asserting on the codes
rather than on the messages, which is the only way this shows up."

The fix went in where it was found and was not swept across the surface. This is
the `gate-clippy-saw-two-crates` shape again: a correction applied to one
instance of a pattern while its siblings kept the behaviour.

All four now call `engine_status`.

### What cannot be asserted, said plainly

**These four are reasoned, not covered.** `ticket_consistency.rs` already asserts
codes on the read path, and its lever -- age the ticket out by writing and
checkpointing with no reader holding the floor, then `do_get` -- reaches `do_get`
only. For the two `get_flight_info` sites the window between taking the snapshot
and counting is inside a single call, so the engine errors they now map cannot be
provoked deterministically from outside. `db.evict_oldest_reader()` is the public
lever for `SnapshotTooOld` and it cannot be made to fire in that window.

The change is still right -- it routes an engine error through the function
written to classify engine errors, and the file already argues why -- but it
should not be reported as tested.

### The one left open, with the premise measured

`engine_status`'s fallback is `internal`, and `CodecError::Invariant` carries two
unrelated things: a statement about the peer's expression, and a statement about
the engine. A probe settled whether a peer can reach the first:
`AnyExpr::Big( Div( Lit 1, Lit 0 ) )` encodes to 20 bytes, `AnyExpr::decode`
accepts it -- the wire validates arity and indices but does not constant-fold a
divisor -- and `yesno_eval::big` then returns `Err( Invariant( "division by
zero" ) )`. So a consumer that divides by zero in a pushed-down expression is
told the server is broken, over Flight and over the channel alike.

It is **not** fixable at either mapping, and that is the interesting part. The
variant cannot be remapped wholesale in either direction: calling every
`Invariant` the peer's fault would report a corrupted extent as a bad request,
which is precisely the inversion `block_seek_many` shipped for a day. The lane
handles escaped only because `KeyLanes::poisoned()` gave the transport a cheap
predicate to ask first. Expressions have no such predicate, so the fix belongs in
the error type, and that is a new variant on `CodecError` touching four crates.
Filed as `a-peers-invalid-expression-is-reported-as-an-engine-fault` rather than
started, because a new variant on a core error enum wants confirming first.

### Four for four

Four defects of one class in two days, across two transports, every one of them
in code that passed both gates and all of its tests. None was found by a test
failing. They were found by asking, of a line that already worked, *who does this
blame*. Two of the four had the reasoning written at the call site and were
right; the two that were wrong had reached for the nearest conversion function.
The Flight one had the reasoning written **sixty lines away, about itself**.

## 2026-10-22 -- The control plane told a backup client its lease was gone while still holding it

Fifth of the same class, and the first one on the control plane. The audit
question is unchanged: *who does this status blame, and what asserts it.*

`yesno-server/src/control.rs` answered three snapshot-lease RPCs --
`fetch_snapshot_file`, `keep_base_snapshot_alive`, `release_base_snapshot` --
with `.map_err( |error| Status::not_found( error.to_string() ) )`. All three.
The reason is visible one file away: `SnapshotManager`'s lease methods return
`SnapshotError`, which is `Box<dyn Error + Send + Sync>`, so the handler had a
message and no category and picked one code for every message it might get.

**Three of the failures those methods can return are the peer's and three are
not.** The peer's: an id no live lease answers to, a name the lease does not
list. Not the peer's: `tokio::fs::File::open` and `std::fs::File::open` on the
server's own snapshot mount, for a name the lease itself handed out; and
`provider.cleanup` failing inside `release`, which is the interesting one,
because the three lines above that `return` put the lease back in the map, set
a retry deadline and spawn an expiry task. **The status said the lease did not
exist; the function's own next statements prove it does.** The module header
says the same thing in words -- "live cleanup failures remain retryable lease
state" -- and `NOT_FOUND` is terminal.

The cost is not cosmetic. `base_backup` in `yesno-server-utils` fails the whole
backup on a release error, so an operator reads `NOT_FOUND: snapshot lease does
not exist or has expired` after a transfer that completed and verified, and the
knob that message points at is the lease TTL. The actual failure is an
`lvremove` that did not run, leaving an LVM snapshot on the volume group that
this process is quietly retrying. And `transient` in `sidecar.rs` retries
`UNAVAILABLE`, `CANCELLED`, `DEADLINE_EXCEEDED` and `UNKNOWN` -- not
`NOT_FOUND`, so the code was also an instruction to stop asking.

**The fix puts the attribution where the knowledge is.** `LeaseError` in
`snapshot.rs` has five variants and the three lease methods return it:
`NoSuchLease` and `NoSuchFile` ( the peer's, `NOT_FOUND` ), `Releasing` ( the
lease exists and is not usable yet, `FAILED_PRECONDITION` ), `Retrying` ( this
server failed and has queued its own retry, `UNAVAILABLE` ) and `Server` ( this
server failed at something retrying will not fix, `INTERNAL` ). The last two are
separate variants rather than one because the two call sites genuinely differ:
a failed cleanup is retried on a timer, while a file the lease promised and the
filesystem no longer has is a broken invariant that will fail the same way
forever. One code for both would have been wrong for one of them.

`FAILED_PRECONDITION` was not available for the server-side cases, and that is
worth recording because it is not obvious: `capture_base` in the sidecar reads
that code on `begin_base_snapshot` as "this server has no provider, take the
network path". The family has spent it. `Releasing` keeps it because that is
exactly what it means and no fallback watches the two calls that return it.

`From<std::io::Error> for LeaseError` giving `Server` is deliberate: the two
`?`s at the end of `open_file` are the easiest place in the method to lose the
attribution, and the conversion keeps it without the call site remembering.

**Why five rounds of tests did not catch it.** `failed_release_is_retried_
without_reopening_the_lease` has covered this exact sequence since the retry
behaviour was written -- release fails, keep-alive refuses, open refuses,
cleanup runs again -- with `assert!( ... .is_err() )` three times. An `is_err()`
cannot see which error, and the status is produced one layer up, so the test was
true and the thing it was closest to was wrong. That is the same shape as
`a_non_ascending_array_payload_is_an_error_not_a_panic` matching `Fault { .. }`
without the status, which hid the `chunk_put` defect two days ago. Both are now
assertions on the category.

**Covered through the real handlers.** `a_lease_failure_tells_the_peer_whose_
fault_it_was` in `control.rs`'s own `mod tests` builds a `ControlService` with
`for_test_with_cleanup_failures( .., 1 )` and asserts four codes from the four
RPCs. The `Server` case needs no seam: `std::fs::remove_file` takes the file
away from under a live lease, which a snapshot's immutability says cannot
happen, and the peer cannot fix it either way. Four sabotages, each restoring
one piece of the old behaviour, fail at their own assertion and nowhere else --
all four collapsed to `NOT_FOUND` fails at the release ( `left: NotFound,
right: Unavailable`, with the message beside it reading "this server could not
finish with the snapshot lease and is retrying", which is what the defect looked
like ); `Releasing` alone fails at the keep-alive; `Server` alone fails at the
fetch; and making `From<io::Error>` yield `NoSuchFile` fails both the new
manager test and the handler test.

**The replication surface was audited in the same pass and is clean.** Two
`Status::internal` sites about a shard image the follower cannot influence, an
`out_of_range` for a shard a follower named that does not exist, and an
`out_of_range` / `failed_precondition` pair on retention and cursor staleness
that already carry their reasoning. The one thing that *looked* like the sweep
miss I keep finding -- `batch_from`'s first call site having no
`WalCursorNotOnRecordBoundary` arm while its sibling eighty lines down has one
with a careful comment -- is not one: that publisher's base is the cursor
itself, so `names_a_record` returns true on its first comparison and the variant
cannot arrive. Only the `over_log` call has a base behind the cursor. A comment
now says so, because the next reader will ask.

Five defects of this class in four days, none found by a test failing. The
pattern in all five is the same and it is not about care: where a function
returns a type that cannot express whose fault the failure was, the status its
caller writes is a guess, and a guess that compiles looks exactly like a
decision. `SnapshotError` is the right type for the provider surface and the
wrong type for the three methods that answer a peer, and the only way to see
that was to ask what the peer is told.

## 2026-10-22 -- Auditing the rest of the status surface, and checking the lease fix against its neighbours

Finishing the sweep the lease defect came out of. `yesno-server/src/guard.rs`
and `auth.rs` are the two remaining consumer-facing status surfaces and both are
clean -- and clean in a way worth copying, because every status there carries
its attribution *at the call site*: "`permission_denied`, never
`unauthenticated`. The caller proved who they are and simply may not; telling
them otherwise invites an infinite retry with a credential that will never
work." `require` even documents its *ordering* ( term before permission,
because a caller on a superseded leader has a worse problem than a missing
permission ). The one asymmetry is `authorize` answering `unauthenticated` for
a missing `Principal` extension and `internal` for a missing `AuthzChannel`,
both of which are wiring failures seated by the same interceptor -- left alone,
because `guard.rs::who` records the fail-closed reasoning for the first and
both arms deny either way.

**A mechanical form of the audit question, and what it found.** The five
defects all have one mechanism: a status whose *message* came from the error and
whose *code* came from nowhere. That shape greps:
`Status::<code>( e.to_string() )` and `Status::<code>( format!( "{e:?}" ) )`
with no match on the error. Twenty-nine sites workspace-wide, which is small
enough to read all of them.

Thirteen are in `yesno-flight`, the file audited yesterday, and that was the
useful thing to check -- a surface reported complete has to survive being asked
again. All thirteen hold: every one is either a `JoinError` from
`spawn_blocking` whose inner result already goes through `engine_status`
( `2436`, `2500`, `2519`, `2544` are the clearest -- `internal` on the join,
`engine_status` on the value ), an Arrow IPC schema failure on a schema this
server built, or, at `2118`, a decode failure on the client's own `FlightData`
stream answered `invalid_argument`. The `snapshot_at` site at `1519` looks bare
and is not: the whole `match` it sits in takes `.map_err( engine_status )` three
lines down, which is the very line yesterday's comment points at. Nine more are
`replication/mod.rs` answering `unavailable` for reads of the leader's own WAL
and image, which is right for a follower whose correct move is to try another
endpoint. So the previous round's report was accurate.

**Then the sweep turned on the change I had just made, and it was right to.**
`fetch_snapshot_file` answers `unavailable` when a mid-stream `seek` or `read`
on the snapshot file fails, and I had just made the `open` of that same file
`internal`. Two codes for what looks like one event, with the half I wrote being
the odd one out -- the same shape as every defect this week.

It survived the check, and the reason is worth keeping because it is not
visible from either line alone. **The open is where the lease's promise is
tested.** A file the lease listed and the mount does not have is "invariants
expected by the underlying system have been broken", which is `INTERNAL`'s own
definition. Past that point the promise has been verified and the descriptor is
live, so a failure is the device misbehaving under it -- transient, retryable,
`UNAVAILABLE`. Different events, correct codes, and both now say so in a
comment, because the split reads like a sweep miss until it is re-derived and
the next reader should not have to.

**One premise I had for the split was wrong, and dropping it does not change
the answer.** I had also reasoned that `UNAVAILABLE` would make a client take a
fresh lease, which retrying the same file cannot. It would not: the sidecar's
`transient` retries only the WAL subscribe, the WAL stream and the term check,
and a failed `refresh_base` ends the archiver run outright -- `break 'run
Err( error )`. `base_backup` propagates either way too. So no client's
behaviour today turns on this code at all, and the choice rests entirely on
what the code claims, which is where it should have rested to begin with. Worth
recording as the kind of argument to distrust: "a client would do X" is
checkable, and I checked it after using it.

Five surfaces audited, five defects, two clean, and the one apparent
inconsistency in my own fix resolved as deliberate. The class is now understood
well enough to state as a rule: **a status is a claim about whose fault
something is, so a function whose error type cannot express that claim must not
be the last word before a status is written.** Where the type cannot carry it
-- `Box<dyn Error>`, a single `Invariant` variant for two kinds of failure --
either the type grows a distinction or the status is a guess. The remaining
known instance is `a-peers-invalid-expression-is-reported-as-an-engine-fault`
in TODO.md, which needs the first of those and is filed rather than started.

## 2026-10-22 -- The Python client can send container payloads, and the encoder needed no Roaring

`three-clients-cannot-send-container-batches` has been open since 2026-10-13:
the container write wire measured 64.8x less wire than one row per set bit, and
only the Rust client could build a batch. The Python, Go and Java clients could
*ask* whether the server accepted containers and could not produce one. Python
is closed.

**The payload encoder was the small half, and the entry's framing of it was
pessimistic in an instructive way.** It said Python and Go "have no
per-container access to a roaring value at all, so for them this is a payload
encoder as well as a wire change", which reads as though a Roaring library were
the thing standing in the way. It was not. A container payload is three fixed
layouts over sorted 16-bit values -- `2 * cardinality` little-endian `u16`s;
1024 little-endian `u64` words with bit `i` for value `i`; a `u16` run count
then `(start, length - 1)` pairs -- and all three are in one table in
`docs/storage-format.md`. `yesnodb.client.containers` implements that table in
about 250 lines with no dependency beyond `struct` and `pyarrow`. **The
documentation being self-contained is what made this cheap**, which is the rule
in CLAUDE.md earning its keep rather than costing anything: a client author
needs no access to `yesno-core` to write a conforming encoder.

**The encoding choice is "smallest valid", and that is a different question
from the one the engine answers.** `yesno-core` chooses with hysteresis --
`BITMAP_DEMOTE` is 3584, well below the 4096 cardinality at which an array
first beats a bitmap -- because it is deciding whether to *re-encode* a
container being mutated, and flapping between representations costs more than
either. A fresh encode has nothing to flap against, and the engine normalizes
whatever arrives, so the client minimizes bytes. Worth stating because copying
`BITMAP_DEMOTE` into a client would look like fidelity and would cost wire.

**Two test layers, chosen because they fail differently.** The unit layer
checks bytes against a decoder written independently from the same
documentation table -- an oracle sharing code with the encoder would agree with
it about a shared mistake -- plus two hypothesis properties: any chunk
round-trips, and no viable encoding is smaller than the one chosen. The
integration layer writes all three encodings through a real `yesnod` and
compares against Python sets, and asserts that all three kinds really appear so
the test is not three names for one path. A payload the encoder got wrong comes
back from the server as `invalid_argument` or decodes to a different set.

**Four sabotages, and all four fail both layers.** A big-endian array payload
fails 6 tests; a run `length` where `length - 1` belongs fails 5; a reversed
bitmap bit order fails 2; and emitting `cardinality - 1` in the cardinality
column -- the `card_m1` confusion the on-disk `ChunkRef` invites -- fails 4. The
last is the one that proves the acknowledgement comparison is live: the client
sums the `cardinality` column rather than counting batch rows, because the
server acknowledges *ordinals applied* and one container row carries up to
65 536 of them. Counting rows would have made every successful call look short
by four orders of magnitude.

**One thing found while reading the server for this.** `codec::decode`'s doc
comment says `card` "is used only to cross-check the decoded intervals" for
runs, and `decode_run( bytes )` does not take `card` at all -- the cross-check
is not there. It does not matter in practice, because a wrong run cardinality
is caught one layer up by the acknowledgement comparison described above, which
is how the sabotage was detected. Left alone rather than fixed: correcting the
comment is a one-line change to `yesno-core` that obliges both gates, and the
sentence is wrong about a parameter that is absent rather than misleading about
one that is present.

Go and Java remain. Java needs only the plumbing, measured on 2026-10-13. Go
needs both halves, but Python having needed no Roaring library is evidence the
encoder is the cheaper half there too, and this module is a direct model.

## 2026-10-23 -- The Go client can send container payloads, and the encoder shrank where the types could carry it

`three-clients-cannot-send-container-batches` is down to Java. `yesno-flight-go`
now has `containers.go` ( ~380 lines with its doc comments ) plus
`InsertContainers`, `ApplyContainers` and `putContainers` on the client, and
`FeatureContainerPut`'s comment no longer says this client cannot build such a
batch.

**The Python module was a direct model and the port was mostly mechanical**, which
is what the TODO predicted. The one place it was not is worth keeping: typing a
chunk's values as `[]uint16` makes three of the Python encoder's checks
*unrepresentable* rather than merely unnecessary. Python has to assert that every
value is in `0..65536`, that a chunk holds at most 65 536 values, and that the run
count stays under the decoder's 32 768-interval bound. In Go the first is the
type, the second follows from the first plus strict ascent, and so does the third
-- strictly ascending `uint16` values cannot produce more than 32 768 intervals.
What remains to check is non-emptiness and strict ascent, which is the part no
type can carry. `EncodeChunk`'s doc comment says this where a reader will look for
the missing checks.

**Arrow memory is the one thing Go has that Python does not**, so the builder and
`ContainerBatches` document who owns a batch and two tests assert it with
`memory.NewCheckedAllocator` and `AssertSize( t, 0 )`. There was no precedent for
a leak assertion anywhere in the Go client; there is now.

**The surface is smaller than Python's on purpose.** `ContainerBatches` returns a
slice rather than an iterator, because `putPairs` already builds its whole record
slice up front and matching the file beats matching the other language. The
allocator is the first parameter because that is arrow-go's own convention, and
`nil` means `memory.DefaultAllocator`.

Both client gates pass: `yesno-flight-go/gate.sh` ( gofmt, `go mod tidy -diff`,
`go vet` with and without the integration tag, `go test -race` both ways against a
freshly built `yesnod` ) and `yesno-flight-python/gate.sh` ( 123 tests ). No Rust
source changed, so neither Rust gate was obliged.

## 2026-10-23 -- A sabotage coarser than the code it tests overstates what the suite covers

Two defects in yesterday's Python container work, both found by porting it rather
than by reading it, and the second is the reusable one.

**The commit granularity was documented backwards.** `insert_containers` and
`apply_containers` both said "one commit per batch". They send `apply`, which
accumulates every batch of the stream into one write batch and commits at end of
stream -- the server says so in as many words at the commit site, and `Apply`'s own
docstring in all three clients says so correctly. The phrase was copied from
`insert_batches`, where it is true. `apply_containers` then went further and
described a hazard that does not exist: "a batch the server reads as the mutation
wire would be refused one round trip later, with some earlier batches already
committed". Nothing commits until end of stream, so the whole call is discarded.

The cost is not cosmetic. A caller reading that cannot bind a read to the version
its write landed at -- which is the entire point of the ack carrying a version --
and a caller wanting atomicity would conclude it has to open a write transaction
to get what `apply` already gives it. **Nothing asserted it**, which is why it
survived a gate; `test_a_container_apply_is_one_commit_however_many_batches` and
the Go test beside it now do, with three single-chunk batches and
`after.version == before.version + 1`. That assertion also establishes, against a
real server, that a commit advances the version by exactly one.

**The run encoder was wrong in a way four sabotages had reported as covered.**
Yesterday's note recorded "a run length off by one ( 5 tests )" as one of four
sabotages proving the Python layers were not vacuous. The sabotage edited
`runs.append( ( start, previous - start ) )`, and in Python that statement appears
*twice* -- once inside `_runs`'s loop and once after it -- with identical text, so
`str.replace` hit both. The same sabotage written against Go hit only the in-loop
statement, because Go spells the second one `return append( runs, ... )`, and it
failed **nothing**: unit 0, integration 0.

The reason is that nothing in either suite put a multi-interval run container on
the wire. A run encoding only wins when the values cluster, and it only wins over
an array when the cardinality is above `ARRAY_MAX` -- so every case that reached a
run encoding reached a *single* interval, written by the statement after the loop.
Re-running the narrowed sabotage against Python confirmed the identical hole
there: **120 tests passed with an encoder that wrote every non-final interval one
value too long.**

Fixed in both clients the same way, and the fix is two things rather than one:

* A hand-written case at the only shape that produces it -- 100 blocks of 50
  values, where 5 000 values shut the array out on cardinality and 100 intervals
  cost 402 bytes against the bitmap's 8 192 -- asserting the *second* interval's
  bytes explicitly, because the second is the one the loop writes.
* A **coverage assertion inside the randomized sweep**: it fails unless all three
  kinds appeared and unless the widest run container it built had at least two
  intervals. This earned its place immediately. The first Go generator produced
  kind 2 for all 200 seeds and nothing else, and the assertion said so on its
  first run. Python's hypothesis strategy -- `sorted( set( uniform draws ) )`,
  `max_size=4000` -- has the mirror-image blind spot: it can produce neither a
  bitmap, because that needs more than `ARRAY_MAX` values, nor a run, because
  uniform draws do not cluster. Both sweeps are now deterministic over named
  shapes for that reason, since the assertion that every encoding appeared has to
  hold inside one test and hypothesis runs each example in its own call.

**The finding to carry.** A sabotage is an experiment on the *suite*, and its
result is only as narrow as the edit. An edit that happens to break two code paths
tells you the suite catches at least one of them, and reading it as "this path is
covered" is a conclusion the experiment does not support. Yesterday's four counts
were honestly recorded and three of them were sound; the fourth measured a
different thing than the sentence next to it claimed. **Prefer a sabotage that
changes exactly one statement, and when a textual substitution is the tool, count
the matches.** Python's `str.replace` and `sed` both replace every occurrence by
default, which is the trap.

The four sabotages, re-run against both strengthened suites, now fail both layers
in both languages: big-endian array values ( Go unit 64, integration 1 ), the
in-loop run length off by one ( Go 35 / 1, Python 2 / 1 ), reversed bitmap bit
order ( Go 32 / 1 ), and an acknowledgement short by one ordinal per row ( Go
1 / 1 ) -- the last confirming the cardinality comparison is live, since the server
acknowledges ordinals and the client must not count rows.

## 2026-10-23 -- Turning yesterday's coverage hole on the crate's own generators, which were healthy and unenforced

Having found that neither client suite put a multi-interval run container on the
wire, the obvious question is whether `yesno-core`'s own property layer has the
same hole. **It does not, and it knew not to** -- `container_values()` in
`proptest_oracle.rs` carries a comment recording that its first version produced
a bitmap in 3 of 258 draws, that "a generator that cannot reach a kind cannot
test it", and one arm exists explicitly so "run containers have more than one
interval". The lesson I spent a day rediscovering in two client languages was
already written down in a Rust test file. It did not travel because a client
author has no reason to read one: `docs/storage-format.md` is what makes a client
encoder cheap, and the *testing* knowledge lives somewhere a client author never
goes.

**Measured rather than trusted**, with a standalone harness under
`.agents-workspace/tmp` that drives the real strategy and classifies each draw
through `Container::from_sorted` plus `optimize`. At 2048 cases: 565 array, 726
bitmap, 750 run, of which **323 hold more than one interval**, and all nine
kernel pairs between 87 and 150 -- including the bitmap x bitmap pair the comment
says the first version never reached. So the generator's promise holds today.

**What did not hold is that anything checks it.** The repair in that comment ends
"check the distribution rather than trusting it: printing the ( kind, kind ) pair
per case is how the gap was found", which is an instruction to a human who has no
reason to be reading it at the moment they edit a weight. The distribution was
verified once, by hand, and has been unguarded since -- and the two client suites
are what that costs.

`container_values_reaches_every_encoding` now asserts it: every kind at least a
tenth of the cases, at least 100 multi-interval runs, every kernel pair at least
20. **It cannot be a `proptest!` block**, which is why it did not already exist --
each case runs in its own closure with no memory of the others, so a property can
assert things about one draw and never that the draws together covered anything.
The strategy is driven by hand with `TestRng::deterministic_rng`, verified to
produce byte-identical counts across runs. The bounds are far looser than the
measurement on purpose: a proptest release may move the stream under a fixed
seed, and a test that fails on a dependency bump for a reason unrelated to this
crate is worse than a loose bound.

**Three sabotages of the generator, two caught and the third correctly ignored.**
Removing the dense arm gives "produced 0 bitmap containers"; removing the
several-stretches arm gives "only 0 of 452 run containers held more than one
interval". Shortening the long-stretch arm from `1..8000` to `1..2` is **not**
caught, and should not be: those draws become one or two values and encode as
arrays, while runs still arrive from the other arm, so nothing the test claims to
protect is lost. A threshold for single-interval runs would be a number invented
for a shape no mechanism identifies as load-bearing.

**The scope here was deliberately not widened.** The audit question -- does a
randomized generator silently reach only one branch -- applies to every generator
in the tree, and chasing all of them is a sweep rather than a finding. This one
was worth doing because the client defect gave it a concrete mechanism and
`container_values` gave it a written claim to check. `scripts/check-feature-bits.py`
got a one-line correction in the same pass: its docstring still said all three
non-Rust clients could name the container bit and none could send one, which has
been two-thirds false since yesterday.

## 2026-10-23 -- A doc comment described a check that never existed, and adding it would have been wrong

`container::codec::decode`'s doc said of its `card` parameter that "for runs it is
used only to cross-check the decoded intervals". `decode_run( bytes )` takes no
`card`. The discrepancy was filed on 2026-10-22 and left as a one-line fix for
whenever something else touched `yesno-core`.

**It was not a one-line fix, because the obvious direction was the wrong one.**
Two readings were available: the doc is stale, or the check is missing. Three
pieces of in-tree evidence pointed at "missing". `decode_bitmap` rejects a
declared cardinality that disagrees with its popcount, and the comment beside it
says why -- "every cardinality identity in `ops::card` silently returns a wrong
number, because they all trust the cached length". `fuzz_targets/decode_container.rs`
takes the cardinality from the fuzzer rather than deriving it, with the comment
"letting the fuzzer disagree with the payload is the point, not a nuisance -- that
disagreement is exactly the bitmap-popcount defect". And its list of four defects
found when the target was written includes the bitmap case, with no run analogue.
So the boundary's stated policy is to refuse a self-contradictory cardinality, and
one of three kinds does not.

**The oracle says otherwise, kind by kind.** Measured against the `roaring` crate:
serialize a one-container bitmap, tamper the declared cardinality in the
descriptive header, and both implementations refuse it -- `Expected cardinality was
21845 but was 43690` against `Invariant( "bitmap cardinality disagrees with
popcount" )`. Do the same to a run container and **both accept it and both report
the payload's own count**, 5000 against a declared 2500. Do it to an array and both
accept it and both return the declared count, because for an array `card` *is* the
payload length -- `2 * card` bytes -- so a wrong one does not contradict the
payload, it selects a shorter one.

So one parameter has three roles: an array's length, a bitmap's cross-check, and
for a run nothing at all. We match the reference implementation on all three,
including on the one it does not check. Adding the cross-check would have made us
stricter than CRoaring on the `.roaring` import path, whose whole purpose is to
read foreign files, and whose leniency policy is already written into
`decode_run`: "Accept anything a conforming writer could emit so foreign CRoaring
files stay readable".

**The M0 gate structurally could not have caught that divergence.** Every other
test in `differential.rs` serializes a set it built itself, so the declared
cardinality always agrees with the payload and a disagreeing file is never
generated. The disagreement has to be constructed. Both sabotages below leave the
other eleven tests green.

**What went in.** `decode`'s doc now states the three roles, records the
measurement and the date, and says plainly that the sentence it replaces described
a check that has never existed. `the_declared_cardinality_is_checked_exactly_where_roaring_checks_it`
in `tests/differential.rs` pins all three verdicts against the oracle: first that
we and `roaring` agree about whether the tampered file is readable, then what
each kind's answer is, so a change that makes both lenient or both strict together
still fails rather than passing by agreeing about something new.

**Both directions are proven live.** Adding the run cross-check -- the exact edit
a future session would make from reading the old comment -- fails the new test and
nothing else in `differential.rs`. Disabling the bitmap popcount check fails it in
the other direction, reporting `Some( 21845 )` against the oracle's `None`, which
is the cached-length lie `BitmapContainer::from_store( store, card )` produces
when the check is gone.

**A smaller finding inside the sabotage.** The run-cross-check edit also failed
three unit tests in `codec.rs` -- `a_run_reaching_the_final_ordinal_is_accepted`
and the two adjacency-coalescing tests -- but not because they test the semantics.
They pass `card = 0`, a don't-care that is only legal because the parameter is
ignored, and 0 is never a valid cardinality. A session doing the tightening would
read those three failures as mechanical and repair them by passing the true count,
after which nothing would stand in the way. That is the difference between a test
that fails incidentally and one that states the oracle's verdict: only the second
has to be argued with. `run_bytes`' doc comment now says the `0` is deliberate and
points at both the decoder's doc and the new test.

**The transferable part.** A comment that describes a check is a claim about
behaviour, and the cheapest reading of a comment that disagrees with its code is
that the code is behind. Here the comment was simply wrong, and the way to find
that out was to ask the oracle rather than to make the code match the prose. The
differential dev-dependency is for exactly this and it cost two scratch binaries
under `.agents-workspace/tmp/run-card-check/`.

**Where the unchecked field is actually reachable, for a client author.** On the
Flight container wire the `cardinality` column is peer-supplied and arrives
beside the payload rather than being derived from it, so this is the one path
where the two can disagree without a corrupt file. Nothing downstream is harmed:
`yesno_arrow::read_containers` passes the column to `decode`, which ignores it for
a run, and `staged_rows` reports `c.len()` from the *decoded* container, so the
chunk that lands and the ordinal count that is acknowledged both come from the
payload. What the client loses is the error -- a run row whose two fields
disagree is accepted silently, where an array or bitmap row is `invalid_argument`
-- and it learns about it only from the acknowledgement comparison, which is
exactly how the ack-short-by-one sabotage was caught on 2026-10-22. The Go and
Python clients derive both fields from the same values, so neither can produce
the disagreement; a third-party client that computes them separately can.


## 2026-10-24 -- The fuzz targets had never been run by anything, and two of the three are saturated

`scripts/gate.sh` prints the three fuzz targets under a banner that reads
`== not run even by --deep`, derived from the directory so the list cannot go
stale. Nothing runs them. The script's own header already names this as the
failure mode it exists to fight: "The fuzz targets, the aged-state measurement
and Valgrind are each documented, each catch things nothing else does, and each
only help when somebody remembers. Several of the bugs found in this codebase
were sitting in front of a tool that could see them for whole milestones."

**The tooling is on this host**, which is what made the complaint answerable
rather than a note: `cargo-fuzz` at `~/.cargo/bin/cargo-fuzz` and a nightly
toolchain, `rustc 1.100.0-nightly ( 5db7f4be8 2026-09-01 )`. So all three ran,
180 seconds each, against their existing local corpora.

**All three are clean**, and no artifact was written:

| target | runs | edges at start | edges at end | corpus |
| --- | --- | --- | --- | --- |
| `decode_container` | 4 024 836 | 274 | 274 | 55 -> 59 |
| `roaring_import` | 538 546 | 801 | 801 | 241 -> 256 |
| `decode_expr` | 19 241 943 | 1 727 | 1 749 | 1 317 -> 1 413 |

**Two of the three found no new edge at all**, and the one that did is the one
whose input comes from a peer. `decode_container` and `roaring_import` are
saturated at their corpora -- four million and half a million executions bought
zero coverage between them -- while `decode_expr` gained 22 edges and 96 corpus
entries and was still climbing when the budget ran out. That ordering is already
written in `decode_expr.rs`'s own docstring and is worth restating as a measured
fact: "A container payload arrives inside a file the server wrote; an expression
arrives from a *client*, through a Flight ticket or a `QueryRequest` descriptor
command, and nothing upstream of the decoder has looked at it." Budget belongs
on that target, and more time on the other two buys nothing until their corpora
change.

**A stale crash artifact that no longer crashes.** `artifacts/roaring_import/`
holds one file, `oom-024f72f2edec1a92241ede347a32c0be273b0287`, 60 bytes, dated
2026-08-25, and it is mentioned nowhere in JOURNAL.md or TODO.md. Replayed, it
executes in 0 ms and returns. So either the defect was fixed and neither the
artifact nor a record was cleaned up, or it was never a defect in the code --
`decode_expr` peaked at **1 040 MB RSS** in this run against libFuzzer's default
`rss_limit_mb` of 2 048, which shows the limit is reachable on this surface
without anything being wrong. **That matters for any gate step**: an inherited
default turns a memory-hungry input into a reported crash, so a replay step has
to set `-rss_limit_mb` deliberately. The artifact is left in place -- it is a
pre-existing file in an ignored directory and not mine to remove.

**What the 24 million executions bought is thrown away per machine.** The corpus
directories are listed in `yesno-core/fuzz/.gitignore`, so the inputs that cost
all of the above compute to discover exist only here. That is the opposite of
this project's policy for the other randomized layer: CLAUDE.md says of proptest
that `tests/*.proptest-regressions` "is a checked-in regression corpus -- commit
new seeds, never delete them to make the suite green". The fuzz corpus has no
such policy and gets the opposite treatment, for no recorded reason.

**Measured what closing that would cost**, because the only reason to leave it is
size. Minimized with libFuzzer's own `-merge=1` into a scratch directory rather
than `cargo fuzz cmin`, which rewrites the corpus in place and would have
discarded the original:

| target | minimized files | content bytes | replay |
| --- | --- | --- | --- |
| `decode_container` | 57 | 969 | 0.07 s |
| `roaring_import` | 249 | 26 144 | 0.76 s |
| `decode_expr` | 1 406 | 125 729 | 0.13 s |
| **total** | **1 712** | **152 842** | **0.96 s** |

So a committed corpus is 149 KB of content in 1 712 files, and replaying all of
it is **under one second** -- a real regression check over inputs that took 24
million executions to find, at a cost that rounds to nothing. The expense is not
the replay, it is building the three instrumented targets, which was 22 seconds
incremental here.

**Not taken, because two parts of it are the maintainer's call**, and filed as
`fuzz-corpora-are-discarded-and-the-targets-run-nowhere` in TODO.md: committing
1 712 files to the tree is a repo decision, and making `cargo-fuzz` plus a
nightly toolchain a gate dependency is another. The second has a precedent that
makes it cheap -- `client_gate` in `gate.sh` already runs a step only when its
tool is present, reports a missing one by name in the verdict, and refuses to
pass silently, which exists because four client gates once ran in CI alone.

**One thing not worth taking.** libFuzzer recommended a dictionary for each
target, and for `decode_expr` it is almost entirely generic integer patterns --
no `YSNX` magic, because the corpus already carries it and mutation preserves
it. A dictionary built by hand from the format's own tag table is the lever on
the unsaturated target; the auto-recommended one is not it.

## 2026-10-24 -- A dictionary written from the tag table is worth eleven times the coverage of none

The fuzz survey earlier today left one lever named and untaken: `decode_expr` was
the only unsaturated target, and the dictionary libFuzzer recommends for it is
not the one to use -- almost entirely generic integer patterns, and without the
`YSNX` magic, because the corpus already carries it and so the recommender never
sees it as valuable. A useful dictionary had to come from the format's own tag
table. It now exists, and the measurement is unambiguous.

**`yesno-core/fuzz/decode_expr.dict`, 55 tokens**, taken from `yesno-wire`: the
six-byte header ( magic, version, and the reserved byte that must be zero ),
whole minimal expressions so a mutator can splice a valid tree rather than
rediscover the header, the list nodes with their `u16` child counts, the leaves
with their payload widths attached, the fold and view selectors in the position
after a subtree where they mean anything, and the eighteen bignum operators.

**A/B, same starting corpus, 120 seconds, two seeds per arm:**

| arm | seed | edges | gain | features | corpus |
| --- | --- | --- | --- | --- | --- |
| no dictionary | 1 | 1 749 -> 1 755 | +6 | 6 191 -> 6 298 | 1 395 -> 1 430 |
| no dictionary | 2 | 1 749 -> 1 757 | +8 | 6 191 -> 6 362 | 1 392 -> 1 444 |
| dictionary | 1 | 1 749 -> 1 825 | **+76** | 6 190 -> 6 871 | 1 395 -> 1 576 |
| dictionary | 2 | 1 749 -> 1 839 | **+90** | 6 191 -> 7 103 | 1 392 -> 1 618 |

The ranges do not overlap, so one run of each would have shown the same
conclusion -- but two seeds per arm is what makes that a statement rather than a
hope, and this project has been burned by the single pair before: the sparse-base
measurement recorded that "baseline materialize ranged 4.09 to 5.89 s across
runs, so a single pair of runs could have shown any conclusion wanted".

**It is not buying coverage by running slower.** Execution rate was 115 403 and
127 655 per second without the dictionary and 119 527 and 113 261 with it -- the
same band. The gain is structural: a `u16` child count and a six-byte header are
things a byte-at-a-time mutator almost never assembles by chance, so the tokens
are openings into the recursive grammar rather than hints about values.

**Four runs, no crash**, and no artifact written in either arm. The corpora used
were copies under `.agents-workspace/tmp/`, so the four arms could not pollute
each other and the crate's own corpus was left alone.

**Two places now say so, both derived rather than listed.** `fuzz/README.md`
carries the numbers and the flag, because cargo-fuzz does not pick a dictionary
up by name. And `scripts/gate.sh`'s fuzz-target block appends
`-- -dict=fuzz/<name>.dict` when that file exists, on the same principle its own
comment already states for the target list: "a hand-written list is the thing
that goes stale, so derive it and the drift cannot recur". Printing the command
without the flag would have been advertising the arm that finds an order of
magnitude less. The path is `fuzz/<name>.dict` rather than `<name>.dict` because
that block tells the reader to stand in `yesno-core`, and the two are not
interchangeable -- checked both ways, and from `yesno-core` the bare name gives
`ParseDictionaryFile: file does not exist or is empty`, which libFuzzer reports
without failing the run.

That last detail is the one worth keeping. A mistyped dictionary path is not an
error: the fuzzer prints a line and carries on with no dictionary at all, which
is exactly the no-dictionary arm above wearing the appearance of the other one.
Any step that passes `-dict` should be read once for `Dictionary: N entries`
before its numbers are believed.

## 2026-10-24 -- Fifteen minutes of `decode_expr` with the dictionary: clean, and flattening

The previous entry's A/B was 120 seconds a run, short enough that it said
little about whether the expression decoder holds up under a real budget. So
it got one: 900 seconds, `-fork=8`, `-rss_limit_mb=4096`, the dictionary
(log read for `Dictionary: 55 entries` before anything else), seeded from the
union of the two dictionary arms' corpora (1638 seeds after libFuzzer's
dedup), on the AArch64 Cortex-X925 development host. Corpus and artifacts
went to a scratch directory, so the crate's own corpus is untouched.

**610,227,772 executions, oom/timeout/crash 0/0/0, no artifact.**

```text
  time    edges   features   corpus
    2 s    1858       7186     1638
   76 s    1893       7597     1792
  190 s    1902       7923     1884
  352 s    1925       8278     2015
  566 s    1937       8484     2076
  829 s    1942       8581     2129
  903 s    1942       8601     2144
```

+84 edges, and the curve is bending over: half the gain arrived in the first
quarter of the run and the last 74 seconds added none. Features were still
moving at the end, so it is not saturated in the sense `decode_container` and
`roaring_import` are, but the cheap part of the dictionary's gain has been
collected. The execution rate fell from about 150k/s to 60k-95k/s as the
corpus grew; that is ordinary for fork mode on a growing corpus and is not a
finding.

What this establishes is the negative it can establish: the decoder a
client's bytes reach first -- `SetExpr::decode`, `AnyExpr::decode` and
`QueryRequest::decode` -- survived six hundred million mutated inputs aimed at
its grammar without a panic, an allocation past the limit, or a hang. It does
not change either of the decisions `fuzz-corpora-are-discarded-and-the-targets-run-nowhere`
hands back; it is the number a "should this run in CI" argument would start
from, and a per-run budget of a few minutes now has a measured curve behind it.

## 2026-10-24 -- A dictionary is a claim about a grammar, and the first one was wrong

**The hand-written `decode_expr.dict` adopted earlier today was structurally
wrong in four places, and its "eleven times" was two lucky seeds.** It is now
replaced by 82 tokens generated by `yesno-wire`'s own encoder. Over six seeds
the new file gains 106-111 edges in 120 seconds; over eight, the old one gained
14-90.

**How it surfaced.** `cargo fuzz coverage` over the 15-minute corpus (needs the
nightly `llvm-tools-preview` component, added today) put `yesno-wire/src/lib.rs`
at 87.6% of lines. Most of the misses are constructors and `Display` impls the
target never calls. Among the decode-path misses was the `FOLD_XOR` arm, which
had zero hits while `FOLD_OR` and `FOLD_AND` were hit. Reading the dictionary
against the decoder explained why nothing *in the dictionary* could help. The
fold tokens were `\x07\x00<op>`, but `TAG_FOLD` is followed by a whole vector
expression and only then by the operator byte, and `\x00` is a set tag, not a
vector tag. `view_*`, `pack_*` and `expand_*` were wrong the same way: `view()`
reads a `u32` set count before the layout byte, and the tokens put the layout
byte straight after the tag. The dictionary header claimed the selectors were
"in the position where they mean anything", and for every one of them they
were not.

**The repair is to stop hand-assembling bytes.** A one-off crate,
`.agents-workspace/tmp/dict-gen/`, builds a minimal well-formed expression for
every node kind (41 of them, across all seven sorts, with `Hole` inside the map
bodies), encodes it with `AnyExpr::encode`, decodes it back, asserts equality,
also checks it is accepted as a pinned `QueryRequest`, and emits two tokens: the
node bytes after the header and the whole encoding. Every token is
well-formed by construction. libFuzzer reports `Dictionary: 82 entries`.

**The A/B, and what it says about the first one.** Same minimized starting
corpus (`.agents-workspace/tmp/cmin/decode_expr`, 1406 files), 120 s per run,
the release fuzz binary run directly, separate scratch corpora per run:

```text
  arm                      seeds   edges gained per seed            range
  no dictionary              6     6, 8, 8, 11, 16, 9               6-16
  hand-written (55 tokens)   8     76, 90, 14, 30, 37, 42, 48, 66   14-90
  generated (82 tokens)      6     107, 111, 108, 106, 109, 110     106-111
```

The first two values in each of the first two rows come from the earlier
A/B. The rest ran twelve at a time on the 20-core host; execution rates were
76k-120k/s across all arms, so no arm was buying coverage by running faster.
No crash or artifact in any run.

So the earlier entry's comparison was correct in direction and wrong in
magnitude. Its two seeds did not overlap the no-dictionary arm, and that was
true. But they were the top of a 76-edge spread, and the median is nearer 45.
That entry cited the sparse-base precedent for why one pair of runs is not
enough, and two seeds per arm turned out not to be enough either: the
hand-written arm's variance was the symptom. A dictionary whose structural
tokens parse gives every seed the same openings, and the generated arm varies
by 5 edges.

**Then the lead itself turned out to be false, and that is a finding about
the instrument.** With a correct XOR fold in the dictionary, `FOLD_XOR` was
*still* at zero over the generated arm's corpus. Probed directly:

- the token on its own, run through the coverage binary, hits the arm
  three times, so the arm is reachable;
- `-merge=1` of that input into a corpus holding only the matching OR fold
  adds 1 feature, so libFuzzer can tell the two apart in isolation;
- `-merge=1` into the generated arm's full corpus (1889 files) adds **0
  features**.

In the optimized fuzzing build, whatever edge the XOR arm takes is already
covered by other inputs, so libFuzzer never keeps an XOR input. Source-level
coverage of the corpus then shows the arm at zero however many times it ran.
**A zero in `cargo fuzz coverage` means "no retained input reaches this
line", not "never executed".** The earlier claim drafted here, that the arm
"had not run once in 610 million executions", does not follow and was removed
before commit. The malformed tokens are still established, by reading the
decoder, and the improvement still is, by the A/B. Neither rested on the XOR
line.

**A second class of zero is real: arithmetic puts it out of reach.** The
per-node `TooManyNodes` checks (`expr`, `vec_expr`, and the int, big and bool
decoders) need more than `MAX_NODES` = 4096 nodes. A node takes at least one
byte and the header six, so the input needs at least 4103 bytes, and
libFuzzer's default `-max_len` is 4096. **At the default settings the fuzzer
cannot reach the node cap except through the junction pre-check**
(`self.nodes + n > MAX_NODES`, checked before reserving). A hand-built
4297-byte input (an OR of 64 ORs of 64 empties, 4161 nodes) reaches the
per-node arm in `expr` on both entry points, so `-max_len=16384` would bring
it into range. One unit test at `yesno-wire/src/lib.rs:2960` covers one
instance. The README now explains both kinds of zero.

**What changed.** `yesno-core/fuzz/decode_expr.dict` was regenerated with a
header recording the construction and the table. The README's dictionary
section was rewritten, with a new section on reading a corpus coverage report.
`scripts/gate.sh`'s comment now carries the six-seed ranges instead of the
two-seed numbers. The TODO paragraph was corrected. Nothing in `src/` changed.

**The transferable part.** A dictionary is input to a search, and nothing
checks it. libFuzzer accepts any byte string as a token, and a token that
cannot parse just makes the search slower and noisier, which looks like
variance. Generate tokens from the encoder whenever there is one. Read a
corpus coverage report as a statement about what the corpus *kept*. And when
an A/B arm's spread is wide, read the spread as a symptom before quoting the
mean.

## 2026-10-25 -- Two saturated fuzz targets were a length cap and a small sample

On 2026-10-24 `decode_container` and `roaring_import` each ended a 180-second
run on exactly the edge count they started with, and this journal, the TODO
and the fuzz README all called them saturated. The day's next finding, that
`decode_expr` looked weaker than it was because its dictionary could not
parse, was reason enough to ask whether "zero new edges" meant "nothing left"
or "nothing reachable". It meant the second for one target and "not enough
runs" for the other.

**`decode_container` could not produce a valid bitmap, by arithmetic.** The
input is a selector byte, four bytes of cardinality and the payload, and a
bitmap payload must be exactly `BITMAP_BYTES` = 8192 bytes. libFuzzer's
default `-max_len` is 4096 ("will not generate inputs larger than 4096 bytes",
in both 2026-10-24 logs), and the corpus's largest file was 93 bytes.
`cargo fuzz coverage` over that corpus shows `decode_bitmap` with every line
after the length check at zero: the `BitStore` construction, the popcount
cross-check and the `Ok`. So the defect this target's header lists second,
"a bitmap whose stated cardinality is not its popcount", has not been
reachable here since the corpus was regrown at the default length. This
zero is a real one, unlike yesterday's `FOLD_XOR`, because no input of
legal length can reach the line at all.

Raising `-max_len` is not the fix. The mutator would still have to grow a
93-byte seed to exactly 8197 bytes, and it changes lengths a few bytes at a
time. The target now reads the selector's high bit as "fit this bitmap
payload": zero-pad or truncate it to 8192 bytes. With the bit clear the
payload is passed through unchanged, so wrong lengths are still fuzzed. Only
bitmaps are fitted, because an array's or a run's length follows from a value
in the input, so padding would make nothing reachable that a short input
cannot already express. Rebuilt with `cargo +nightly fuzz build`, and `cargo
fmt --check` passes in the fuzz crate.

Then 300 s with `-fork=4` from a scratch copy of the corpus: **36 231 915
executions, 291 -> 343 edges, no crash, OOM or timeout.** The target that had
gained nothing in 4 million runs gained 52. Coverage of the new corpus has
`decode_bitmap`'s length check at 41, the popcount comparison at 39, the
mismatch rejection at 1 and `Ok` at 38. Nineteen `codec.rs` lines at zero
before are covered now.

**`roaring_import` was undersampled.** It runs at roughly 2 000 executions a
second, against 25k-38k for `decode_container` and 100k for `decode_expr`, so
538 546 executions was a small sample. Two 300 s runs on four workers from the
same corpus, about 3 million executions each:

```text
  max_len        edges
  default        812 -> 841   (+29)
  16384          812 -> 849   (+37)
```

One run per arm, so the 8-edge gap is within noise. Running longer is what
helped, not the bigger limit. Neither run produced an input over 1132 bytes,
so **a bitmap container from the input file is still unreached**. The 150
bitmap decodes in this target's coverage come from its round trip: a dense set
from a small run container is written back out as a bitmap and re-read. The
popcount-mismatch line is at zero there, which is the tell, because our own
writer never produces a mismatch. `decode_container` now covers the bitmap
decoder itself, so what remains uncovered in `roaring_import` is the file
framing around a bitmap container. A seed holding a real bitmap container,
written with the `roaring` crate, would cover it, but corpora are gitignored
and whether to commit them is the open decision in
`fuzz-corpora-are-discarded-and-the-targets-run-nowhere`.

**What changed.** `fuzz_targets/decode_container.rs` gains the fitted mode,
with a comment giving the reason and the date. The fuzz README's budget
section is rewritten. The TODO item carries a dated correction under its
"two of three are saturated" paragraph, which stays as the record.

**The transferable part.** "No new coverage" is a statement about the search,
not about the code under it. Before calling a fuzz target saturated, check
three things: whether the input format can reach each accept path within
`-max_len`, whether coverage of the corpus has zero-count lines past a length
check, and whether the execution count is large for this target's speed rather
than for some other target's. Yesterday's entry checked none of them, and
reported a number that was true about the run and false about the decoder.

## 2026-10-25 -- The node budget was enforced by seven decoders and tested in none

`MAX_NODES` is enforced by a two-line check at the top of each of
`yesno-wire`'s seven recursive decoders (`expr`, `vec_expr`, `int_expr`,
`vec_int_expr`, `big_expr`, `big_vector`, `bool_expr`), plus a pre-check at
each list node that refuses a child count the remaining budget cannot hold.
The only unit test touching the cap, `a_lying_child_count_does_not_allocate`,
reaches the pre-check. **No test reached a per-node check**, and the fuzz
target could not stand in for one. At the default `-max_len` of 4096 no
accepted expression can approach 4096 nodes, and the target's only
node-related assertion is a bound on `keys()`. A decoder that stopped
counting its own nodes would have passed every check this tree runs.

**The fuzzer does not close it at a larger length either.** `decode_expr`
for 300 s on eight workers at `-max_len=16384`, with the dictionary
(`Dictionary: 82 entries` read from the log first): 239 042 927 executions, no
crash, OOM or timeout, and 11 corpus inputs over 4096 bytes, the largest
11 729. Coverage of that corpus has the per-node arms in `expr` and `vec_expr`
at 2 each. The arms in `int_expr`, `vec_int_expr`, `big_expr`, `big_vector`
and `bool_expr` are still at zero, as is `bool_expr`'s depth check. Reaching
them needs a tree whose 4097th node falls in that sort, and nothing in the
search aims at that.

The first attempt at this run wrote `-dict=$PWD/...` inside `( cd $D && ... )`,
so `$PWD` expanded to the scratch directory. In fork mode libFuzzer printed
`ParseDictionaryFile: file does not exist or is empty` and **exited** rather
than running without the dictionary, which is safer than the non-fork
behaviour recorded on 2026-10-24. Either way the log check caught it.

**`every_sort_counts_against_the_node_budget`**, in `yesno-wire`'s test
module, pins the cap per sort at the exact boundary. Each case is a list or
junction of 600 elements of a fixed shape, padded with one-node fillers so
the total is exactly `MAX_NODES` (which must decode) or `MAX_NODES + 1` (which
must be refused with `TooManyNodes`). Each shape is chosen so the sort under
test supplies a large share of the nodes: `cardinality( empty )` for int,
`at( [ 0 ], 0 )` for int vector, `read( empty, 1 )` for big,
`fold( [ 1 ], add )` for big vector, `map_bool( [ empty ], contains( _, 0 ) )`
for bool, and `fold( [ empty ], or )` for set vector. Every case is full of
sets, so it also covers the set decoder. The `MAX_NODES` side is what keeps
the count honest: the test passed on its first run, and an off-by-one in any
shape's node count would have failed one side or the other.

**Sabotaged one decoder at a time**, by deleting its `self.nodes += 1` from a
scratch copy of `lib.rs` and running the test against it. All seven fail:

```text
  expr           -> int: one node past MAX_NODES must be refused
  int_expr       -> int
  vec_int_expr   -> int
  big_expr       -> big
  big_vector     -> big
  bool_expr      -> bool
  vec_expr       -> bool
```

(Each line names the first failing case; the loop stops there.) The file was
put back from the scratch copy and confirmed byte-identical with `cmp`.

This is the point `CLAUDE.md` makes about the allocation tests, applied to a
bound rather than a kernel: a budget enforced in several places is several
implementations, and only a test that can fail for each of them keeps them
all honest. The fuzz target's check on whatever it accepts reads as covering
this, but it is vacuous unless the fuzzer can produce an input near the bound,
and at the default length it cannot.

## 2026-10-25 -- Six depth checks pinned at the boundary, and the seventh cannot fire

The node budget entry above has a twin. `MAX_DEPTH` (32) is also enforced by
each of the seven `yesno-wire` decoders separately, and `depth_is_bounded`
tested only the set decoder, five levels past the limit, so neither the other
six checks nor the boundary itself were pinned.

**A whole over-deep payload cannot pin a check.** A node with children that
is missing its own check is still refused, one level down, by its child's.
So `every_sort_refuses_one_level_past_the_depth_limit` cuts each payload
instead: it encodes the same tree twice with two variants of the target node
whose first differing byte is inside that node, and keeps only the common
prefix. The decoder then arrives at the target with nothing left to read. At
depth `MAX_DEPTH` the check must pass and the read fail with `Truncated`, and
at `MAX_DEPTH + 1` the check must fire first with `TooDeep`. Depth is raised by
a chain of one-child `and`s for the set-rooted cases and of `neg`s for the
big-rooted ones; set, set vector, big, big vector, int and int vector each have
a case.

**Sabotage, two mutations per decoder** (`depth > MAX_DEPTH + 1` to disable a
check, `depth >= MAX_DEPTH` for an off-by-one), each on a scratch copy restored
and `cmp`-confirmed after every run:

```text
  expr, int_expr, big_vector, big_expr,
  vec_int_expr, vec_expr        off: fails   ge: fails
  bool_expr                     off: passes  ge: passes
```

**The bool check is unreachable from any input, by construction.**
`bool_expr` has one caller, the `map_bool` arm of `expr`, and that arm decodes
`vec_expr(depth + 1)` before `body(depth + 1, bool_expr)`. So a bool is never
entered at a depth its vector sibling was not already admitted at, and every
vector node has a child one level deeper, so the deepest legal bool is at
`MAX_DEPTH - 1`. Replacing the check with `if false` leaves all 50
`yesno-wire` tests passing. The check stays, with a comment saying why, for the
next position a bool is decoded from.

**This corrects the previous entry**, which listed `bool_expr`'s depth check
among the arms the fuzzer had not yet reached. It is not that the search did
not aim there: there is nothing to reach. A zero in a coverage report can mean
"never retained", "unreachable at this length", or, as here, "unreachable".

## 2026-10-25 -- Padding a truncated file reaches input-read bitmaps, but only with the right fill

`roaring_import` had never decoded a bitmap container read from its input.
The format stores one as 8192 bytes, libFuzzer's default `-max_len` is 4096,
and even at 16384 no corpus input grew past 1132 bytes. The bitmap decodes
its coverage showed were the target re-reading its own serialization.

**The fix uses two properties the parser already has.** `deserialize_u64`
ignores trailing bytes, and every short read reports
`Truncated { expected, found }`. So the target now checks the input as
before, then, while the result is `Truncated`, pads by exactly
`expected - found` and checks again: at most 8 rounds and 64 KiB
(`FIT_ROUNDS`, `FIT_MAX_LEN`). An input that parses is never padded, and every
padded input is just another input the property must hold for.

**A/B, the minimized corpus (249 files), 300 s, `-fork=4`, two seeds an arm,
0 crashes, OOMs and timeouts in all six runs.** Edges are first and last
status line; "input bitmaps" is corpus files whose fitted form parses with at
least one container that is not run-flagged and declares a cardinality over
4096. That count comes from a scratch probe that walks the container headers
itself, under `.agents-workspace/tmp/fit-roaring/probe/`.

```text
  arm            edges          executions        input bitmaps
  base           812 -> 817     2.31 M, 2.07 M    0, 0
  zero fill      851 -> 853/856 1.92 M, 1.91 M    0, 0
  last-byte fill 853 -> 875/872 1.46 M, 1.87 M    31, 31
```

**The zero fill was not enough, and coverage said why.** In its corpus
`decode_bitmap` ran 156 times and returned `Ok` 131 times, the same 131 as the
bitmap re-encodings, so every input-read bitmap failed the popcount check. The
portable format reads a bitmap only when the declared cardinality is over
4096, so the payload needs over 4096 set bits matching the declaration
exactly, which is at least 513 bytes the fuzzer must write itself. The fill
is now the input's last byte. A `0xFF` fill under a declared 65536 is a full
bitmap, and an input ending in `0x00` pads exactly as the zero-fill version
did.

**The first probe was wrong, and in a misleading direction.** It counted
`Container::Bitmap` in the *decoded* set and reported 68 such files in the
*unpadded* base corpus, where no input exceeds 1132 bytes and so none can
carry an 8192-byte payload, so none of them came from the file. Counting
what the file declared, rather than what came out, gave 0 there, as it must.

The cost is speed, about a quarter fewer executions, because the inputs that
matter are now 8 KiB. `decode_container` already fuzzes the bitmap codec
directly; what this adds is that codec reached through the file framing,
which is the subject of this target.

## 2026-10-25 -- The wire format was canonical in bytes, and the fuzz target only checked it in values

A coverage report of `decode_expr` showed `SetExpr::encode` at zero, which
led to reading what the target asserts about re-encoding. It decodes, encodes
and decodes again and compares the two *values*. Its header says the format
is "canonical by construction", but the value fixed point cannot see the
failure that phrase rules out: a decoder that accepts a second spelling and
normalizes it. Both spellings decode to one value, that value re-encodes
consistently, and the check passes.

**Probed before asserting.** A scratch crate,
`.agents-workspace/tmp/canon-probe/`, replayed every accepted input in the
three `decode_expr` corpora (the 900 s run's, the minimized one and the
in-tree one) and compared `encode( decode( b ) )` with `b`: **1 568 of 1 568
expressions and 54 of 54 requests re-encode to their exact input.** The
reserved header byte is checked, an unpinned request with a nonzero version
field is refused, and literals and views refuse non-canonical forms. So the
byte property is one the format already has, and the target now asserts it
for both `AnyExpr::decode` and `QueryRequest::decode`.

**Sabotage.** In a scratch copy of `yesno-wire`, the refusal of a nonzero
version field on an unpinned request was deleted, and both the new target and
the committed one were built against it. 120 s each, one process, seed 1, the
minimized corpus and the dictionary (`Dictionary: 82 entries` in both logs):

```text
  committed target   13 499 321 executions, nothing found
  new target         crashed within ~10 000 executions:
                     "an accepted request is not the canonical spelling of its value"
```

The crashing input is `YSNQ 01`, flags `00`, then version bytes
`00 00 00 00 00 01 59 53`, which is the sabotage exactly. Against the
restored decoder it is refused in 0 ms. Both files were put back from scratch
copies and confirmed identical with `cmp`.

This is the dictionary lesson again from the other side: the target looked as
if it checked canonicality, and the sentence that said so was true of the
format and not of the target.

**A clean run of the new target**, against the real decoder: 300 s,
`-fork=8`, `-max_len=16384`, the dictionary, seeded from the 900 s run's
corpus. **183 613 492 executions, 0 crashes, OOMs or timeouts**, edges
1914 -> 1936. No legitimate second spelling turned up for the assertion to
trip on.

## 2026-10-25 -- The container target had the same gap, with two deliberate exceptions

`decode_container` round-tripped *contents* only, so it had the gap just
closed in `decode_expr`. A container payload is not canonical in bytes
everywhere, though, and both exceptions are policy, documented at
`codec::decode` and `decode_run`:

- a **run** container's declared cardinality is ignored, because the `roaring`
  crate ignores it too (pinned in `tests/differential.rs` since 2026-10-23);
- **touching runs are coalesced**, because the Roaring spec forbids overlap
  and not adjacency, so a conforming foreign file may carry `[0,3],[4,7]`.

**Probed first**, with `.agents-workspace/tmp/canon-container/`, over the
minimized, in-tree and fitted-bitmap corpora read the way the target reads
them: **100 accepted payloads re-encode identically, 23 run payloads
re-encode to exactly what an independent coalescing gives, and 0 are anything
else.** The probe's first run printed several runs accepted under a declared
cardinality of 3 211 274, which looked like a defect until the doc comment
above `codec::decode` turned out to say why.

So the target now asserts that decode keeps the kind, and that the
re-encoding equals the payload, or for a run the payload with touching runs
merged by a coalescing written in the target. The declared cardinality is not
part of the payload and is not compared.

**Sabotage**: `decode_array` was made to accept spare trailing bytes and
ignore them, which preserves contents exactly. 120 s each, seed 1, the
minimized corpus:

```text
  committed target   3 374 314 executions, nothing found
  new target         crashed within ~360 executions:
                     "an accepted Array payload is not the canonical spelling of its contents"
```

`codec.rs` and the target were restored from scratch copies and confirmed
with `cmp`, and the crashing input executes cleanly against the real codec.

**Clean run against the real codec**: 300 s, `-fork=4`, seeded from the
fitted-bitmap corpus, **34 122 127 executions, 0 crashes, OOMs or timeouts**.
Edges stayed at 395 the whole run, so this says the assertion has no false
positive on what the search reaches, not that the search grew.

## 2026-10-25 -- A byte check that `roaring_import` does not get, and why

After the two byte checks above, the obvious third was in `roaring_import`:
assert that re-serializing the re-read of our own output gives the same
bytes, `serialize( deserialize( serialize( s ) ) ) == serialize( s )`. It was
written, passed over 1 574 corpus inputs, and **taken out again**, because no
plausible regression trips it.

A foreign file cannot be held to its own bytes, since its writer chose each
container's kind, so the check has to start from our serialization. Then any
deterministic change the reader makes is applied twice: `s` already carries
it from the first read, and the re-read applies it again to no effect. Decoding
every small run as an array, re-optimizing each container on read, and
dropping empty containers would all pass. Only a reader that changes a
representation it itself produced would fail, and nothing suggests one. A
writer and reader that disagree about a kind already change *contents*, which
the target checks.

The test that separates this from the two that stayed: each of those has a
sabotage the old target misses and the new one catches within seconds. For
this one I could not write one that was not contrived, so it does not earn a
line in the hot loop.

## 2026-10-25 -- The mmap decoder repeats the run checks, and nothing compared the copies

`codec::decode_buffer` is the zero-copy path `db::store` reads segment pages
through. Its module note is explicit that it does *not* share `decode`'s
contract: pages arrive CRC-verified, so it skips an array's ordering and a
bitmap's popcount on purpose. Its **run** arm is the exception. To keep the
pairs shared it repeats every check `decode_run` makes -- a run past the
chunk, overlap or descent, touching runs (by handing off to `decode`), the
total -- in its own loop. That is a second implementation of a validation,
and nothing compared the two: the `decode_container` fuzz target never
called `decode_buffer`, and its unit tests cover alignment and bounds, not
run content.

**Measured, not argued.** With the overlap check deleted from the shared arm
only, **all 1 283 `yesno-core` tests passed**, because every other caller hands
`decode_buffer` runs this crate wrote.

**Two guards, one per layer.**

- `decode_container` now calls `decode_buffer` on every input at three
  placements: an address that is 0 mod 8 (everything shared), 2 mod 8 (`u16`
  data shared, a bitmap copied) and 1 mod 8 (nothing shared). Wherever
  `decode` accepts, `decode_buffer` must give the same kind, cardinality,
  contents and encoding. On runs the verdict must match on every input,
  because both paths claim the same checks. Arrays and bitmaps that `decode`
  refuses are not asserted, since that difference is the documented contract.
- `codec::tests::decode_buffer_and_decode_agree_on_runs` is the copy the gate
  runs: seven handcrafted run payloads (disjoint, touching, the final
  ordinal, overlapping, descending, a repeated start, past the chunk) at 0
  and 1 mod 8, plus an `is_shared` assertion so the aligned case is known to
  reach the arm it is about.

**Sabotage**, each on a scratch copy of `codec.rs` restored with `cmp` after:

```text
  shared arm without          unit test    fuzz target
  the overlap check           fails        crashed on a corpus input, before mutating
  the past-the-chunk check    fails        (not run)
  the adjacency hand-off      fails        (not run)
```

The adjacency case is why both compare **encodings** and not only contents.
Leaving touching runs unmerged keeps contents and cardinality identical, so
the first draft of the test passed it. It is still a container every run
kernel assumes cannot exist.

Clean runs against the real codec: 300 s at `-fork=4`, 13 540 143 executions,
then 180 s with the encoding check added, 9 757 167, with 0 crashes, OOMs or
timeouts in either.

**A check that cannot fire, noted rather than removed**: `total > CHUNK_CARD`
in both run paths. Runs that ascend without overlap inside a 16-bit chunk
total at most 65 536, which is `CHUNK_CARD`, so the refusal is unreachable
once the overlap and past-the-chunk checks pass. It is cheap and protects
the next edit to the loop, the same reasoning as the `bool_expr` depth check
above.

## 2026-10-26 -- A TLS test hung the gate for eleven hours, because nothing in it had a deadline

Two gate runs on 2026-10-25 failed to finish, for different reasons.

**The first was OOM-killed** while compiling the workspace test binaries.
The `codec.rs` test change had invalidated `yesno-core`, so every crate
rebuilt at once on 20 jobs, on a host that other sessions were also using.
The kernel log was not readable from the session, so what the OOM killer chose
is not known. The rerun was capped with `CARGO_BUILD_JOBS=8` and sampled
`free -m` every 2 s: **system memory used peaked at 63 GB of 121 GB** during
that compile phase, everything on the host included. That is a ceiling to
know about: a full rebuild at the default job count is within reach of the
host when anything else is running.

**The second hung.** `yesno-server/tests/tls_reload.rs` stopped writing at
21:49 and was found at 08:36 with all four tests "running for over 60
seconds". The 13 threads of the test process were all asleep (`ep_poll`,
`futex_do_wait`), so it was a future that never completed, not a spin. The
four tests serialize on one `ROTATION` mutex, so one hung while holding it and
three queued behind it. Every network step in the file -- the `connect` in
`client()`, `get_flight_info` in `assert_served` and `assert_refused`, the
`handshake` and its stream in `whoami`, the call on the connection held across
the rotation -- was awaited with no bound. Only `sighup_rotates_the_certificate`
had a deadline, and only around its polling loop.

**It does not reproduce**: 5 runs through cargo, then the gate's own binary
(`tls_reload-e3d0...`, the workspace feature set) 100 times in sequence and
100 times as five rounds of 20 in parallel, under a 60 s or 120 s `timeout`.
All passed, each run taking about a second. So the cause is not known. What is
known is that the file could turn a stall into a gate that never ends.

**The fix bounds every step** with `bounded( what, f )`, a 30 s
`tokio::time::timeout` that panics naming the step. It loosens no assertion:
before, a stalled step waited forever, and now it fails. `tokio::sync::Mutex`
does not poison, so the queued tests still run after one fails. Shown to be
wired by setting the bound to 1 ms on a scratch copy, which failed two tests
with `before any bad rotation: no answer within 1ms` and
`the handshake: no answer within 1ms`. Restored, 20 runs out of 20 pass.

**Note** for whoever next waits on a gate in the background: the first rerun
here lost its log, because `rm -f log && ( monitor loop ) & gate > log` puts
the `rm` in the background job, where it ran after the shell had opened `log`
for the gate and unlinked it. The output was still reachable as
`/proc/<pid>/fd/1` and was recovered with
`tail -c +1 -f --pid=<pid> /proc/<pid>/fd/1`.

## 2026-10-26 -- A yesno scan could not be cancelled, timed out or terminated

Surveying for unbounded waits after the `tls_reload` hang found two in
production code with no timeout at all. The one with consequences was
`yesno-pg`'s Flight transport. PostgreSQL's executor is synchronous, so each
RPC was a `block_on` on a current-thread runtime, and nothing in `yesno-pg`
called `check_for_interrupts!` anywhere.

**Demonstrated before fixing**, in a container from the `yesno-e2e:local`
image, built with the gate's own Bazel cache (`scripts/scratch.sh` must be
sourced first or `pgrx-pg-sys`'s build script fails with a bare
`No such file or directory`). A cluster was started by hand, and a Python
listener accepted connections on 127.0.0.1 and never wrote a byte. Probe at
`.agents-workspace/tmp/pg-cancel-probe/probe.sh`, `statement_timeout = '2s'`:

```text
                                   before                     after
  pg_sleep( 10 ), the control      cancelled at 2.0 s         cancelled at 2.0 s
  count(*) on the silent server    blocked at 40 s (killed)   cancelled at 2.0 s
  a row scan on it                 blocked at 40 s (killed)   cancelled at 2.0-2.1 s
  pg_cancel_backend                still blocked 20 s later   ended in ~2 s
  pg_terminate_backend             still blocked 20 s later   ended in ~2 s, FATAL as usual
  one session, two cancels, SELECT --                         served
  server log, PANIC or crash       --                         0
```

`pg_stat_activity` showed the blocked backends as plain `active` with no wait
event, so nothing would point an operator at the cause, and `SIGKILL`, the
only remedy, makes the postmaster reinitialize every session.

**The fix adds no timeout of its own.** All three mechanisms only set the flag
`CHECK_FOR_INTERRUPTS` reads, so the fix is to reach that check while waiting.
Every wait in `transport/flight.rs` goes through `wait`, which loops a
50 ms `tokio::time::timeout` around the future and runs
`pgrx::check_for_interrupts!` between polls. For a cancel or terminate, pgrx
turns the `ERROR` into a panic that unwinds out of `block_on` and back into
PostgreSQL's error. Any other pending interrupt is processed and the wait goes
on. How long a statement may wait stays `statement_timeout`'s decision. Two
details worth keeping:

- the macro expands to `#[allow(unused_unsafe)] unsafe { ... }`, which is
  only legal in statement position, so `|| pgrx::check_for_interrupts!()`
  fails to build with E0658 and the closure needs a block body;
- the tick is injectable (`wait_ticking`), so three unit tests run without a
  backend, a panicking tick standing in for the cancel. One of them asserts the
  runtime still works after the unwind, because the transport keeps it for the
  next statement.

**Regression**, in `e2e/postgresql/postgres.py` through a new fixture verb
pair, `fx_silent_start` / `fx_silent_stop`. It creates a foreign table on the
silent listener, sets `statement_timeout = '1s'`, runs a count and a scan, and
asserts both report the timeout and that the session then answers a plain
`SELECT`. With `flight.rs` reverted inside the container, the first version of
that block **hung for 20 minutes**. The runner's `--timeout 300` does not
interrupt a host call (filed as
`the-e2e-runner-timeout-cannot-end-a-blocked-host-call`), so that `psql` now
runs under `/usr/bin/timeout 60`, and the reverted build fails in 60.7 s with
"a server that never answers held the backend for 60 s past a 1 s
statement_timeout". Restored, it passes in 27 s.

**The channel transport has the same defect and is not fixed.** Against a
silent Unix socket, a 2 s `statement_timeout` was still blocked at 30 s and
survived `pg_terminate_backend`. Its client is `yesno-plugin`'s synchronous
one, so the remedy belongs in that client and is filed as
`the-pg-channel-transport-ignores-cancel-and-terminate`.

`apply`'s commit is interruptible along with everything else. A cancel inside
`commit_write` leaves the server's outcome unknown, the ambiguity
`fdw-two-phase-commit` already records for a dropped connection, and a commit
that could not be cancelled at all was the worse of the two.

## 2026-10-27 -- The channel client gets a wait hook, and a poisoned lock is the broken flag

The second half of yesterday's cancellation defect: `yesno-pg`'s channel
transport waits inside `yesno-channel`'s synchronous client, which is shared
with the C ABI, so the remedy went into the client and is opt-in.

**`Client::connect_waiting( path, name, Some( hook ) )`.** Before the greeting
and before every read and write, the client `poll`s the socket for 50 ms at a
time and runs `hook` whenever it is not ready. `EINTR` from `poll` counts as
not ready, because the signal that interrupts it is usually the one the hook
exists to notice. `Client::connect` is `connect_waiting( .., None )` and
behaves exactly as before, so no other consumer changed. `read_frame` already
kept a partial frame in the connection's buffer and only ever called `read`,
so wrapping the socket in a reader that waits first was all the frame layer
needed.

**The hook ends a wait by unwinding, and the unwinding is also the record of
it.** The connection sits behind a `Mutex` held for the whole exchange, so a
hook that panics partway poisons it. Nothing else can, short of a bug, and a
bug leaves the stream just as unpaired: the frames carry no request
identifiers, so the next response read would belong to the abandoned request.
So `Client::is_broken` is `is_poisoned`, and the four poisoned-lock branches
now say "an earlier request on this plugin channel was abandoned partway" and
not "the lock was poisoned". `ChannelTransport::client` drops a broken client,
with the snapshot and scan it served, and connects afresh. The `PINS` that
reference the old connection are cleared on `XACT_EVENT_ABORT`, which a
cancel always reaches.

**Tests that fail rather than hang.** Two unit tests drive a scripted server
over `UnixStream::pair` (`Client::handshake` was split out of
`connect_waiting` for them): one greets and then falls silent, and a hook
panicking on its third tick must end `snapshot()`, leave the client broken,
and have the next call refuse naming why; the other never greets, and the
hook must end the handshake. With either wait removed, the first draft of the
tests **hung** for the full 120 s `timeout`, which is the `tls_reload` failure
mode all over again. So each runs its call on a thread with a 10 s
`recv_timeout`, and the same two sabotages now fail in 10 s with "the wait did
not end: the hook is not being run".

**Regression**: `fx_silent_start( dir )` now also listens on a Unix socket in
`dir` and returns both addresses, and `postgres.py` runs the same three
statements against `silent_flight` and `silent_channel`. With `channel.rs`
reverted to the plain `connect` it fails in 62.9 s naming `silent_channel`.
Restored, `//yesno-pg:unit` and `//e2e/postgresql:regress` pass together in
141 s. The hand probe gives a 2 s cancel on the channel too.

## 2026-10-27: The runner's time limit never counted time spent in a verb

**Found while closing `the-e2e-runner-timeout-cannot-end-a-blocked-host-call`.**
That entry said monty's `max_duration` cannot interrupt a blocked host call.
Reading `monty-types` 0.0.21 shows it is worse. `ResourceTracker` runs its
clock only between `on_execution_start` and `on_execution_stop`, and the VM
calls the stop at every suspension, external calls included. So the limit is
on interpreter time alone. A scenario of many short verbs ran past `--timeout`
exactly as freely as one blocked verb, and nearly every scenario's time is
verb time. `DEFAULT_TIME_LIMIT`'s comment, "how long a single scenario may run
before it is killed", had been describing a wall clock nothing enforced.

**Before changing the meaning, checked that no gate depends on the old one.**
Every limit in the tree already reads as a wall-clock budget with room left:
- the cargo suite runs all of `e2e/scenarios/` in 44 s, with 120 s each;
- `postgres.py` passes in 30 to 60 s against 300;
- operator runs 214 to 272 s against 1200;
- filesystems runs 39 to 47 s against 1200;
- java runs 1.5 s against 600.

**Two halves, because the runner is not the one blocked.**
- **The runner.** `execute` takes a deadline at the start and checks it after
  every verb. Past it, the scenario ends with the new `E2eError::TimedOut`,
  naming the verb and call number, and the script is not resumed, so a late
  answer cannot be caught and carried on from. The verb's own error goes on
  the end of the message.
- **The fixture.** `fx_run` and `fx_run_merged` now poll their child, backing
  off from 1 ms to 25 ms, and kill it at the deadline, which
  `FixtureState::set_deadline` hands them. Their error says what was still
  running. `fx_wait_ready`, `fx_wait_output` and `fx_close` shorten their own
  timeouts to the deadline. stdin is written from a thread, so a child that
  stops reading cannot block the write.

**Only the direct child is killed.** A process group would reach a wrapper's
grandchildren, but a child in its own group no longer gets the Ctrl-C or the
group kill a test runner sends the harness, and an orphan left by an
interrupted run is the worse leak. Output now goes to files rather than
pipes: the old `output()` waited for EOF, so a grandchild holding a pipe open
could hold the wait as well.

**Both tests fail with their half disabled, checked:**
- `a_verb_blocked_on_a_child_is_ended_at_the_limit` runs `/bin/sleep 30`
  under a 1 s limit. With the fixture deadline off, it runs the full 30 s and
  fails on the message.
- `a_scenario_spending_its_time_in_verbs_is_ended_at_the_limit` makes twenty
  0.2 s calls under a 1 s limit. With the runner check off, both tests fail:
  the fixture's `RuntimeError` reaches the script as an ordinary exception
  instead of ending it. With both halves off, the second test passes after
  4 s, which is the state before this change.

**Still not covered:**
- A verb blocked in-process, on a network call or a lock, is caught only when
  it returns.
- The aws, operator, cloud, search and filesystems modules spawn processes
  outside `fixture.rs`, with waits of their own.

`postgres.py` keeps its `/usr/bin/timeout 60` around the silent-server `psql`.
It fails in 60 s and names the cause, where the runner would now fail it at
300 s and name only the verb.

`fx_wait_ready`'s probe command gets the readiness timeout as its own
deadline. Before, a probe that hung held the wait past that timeout,
indefinitely until today and up to the scenario's deadline after the first
cut of this change.

## 2026-10-27: The Java client sends container batches, and a valid wrong payload is what the read-back is for

**Closes `three-clients-cannot-send-container-batches`.** Java was the last
client that could ask whether the server accepts container batches but could
not build one.

**An encoder of its own, though the entry had measured that none was
needed.** On 2026-10-13, Java's public `ContainerPointer` route was shown to
produce payloads the shipped decoder accepts, and that still holds. The route
was declined anyway. It brings four traps:
- a protected container accessor;
- a serialized size two bytes larger than an array payload;
- big-endian `ByteBuffer`s by default;
- a 32-bit bitmap that reaches only `prefix48 < 2^16`.

It would also couple the wire to a library's container choice. Against that,
the encoder is about 150 lines whose layouts fit a three-row table, and the Go
port it copies has already been through two rounds of defects.
`ContainerChunk.ofBitmap` reads a `RoaringBitmap`'s values and encodes those,
so a caller holding one still has a one-call path.

**The surface:**
- `ContainerChunk` is a record: key, `prefix48`, kind, cardinality and payload.
  The payload is copied in and out, and equality compares its content.
- `ContainerChunk.encode` builds one chunk from its sorted 16-bit values.
- `ofOrdinals` takes unsorted, repeating, raw unsigned ordinals.
- `YesnoClient.applyContainers` sends them as one commit, in batches of 2048,
  and compares the acknowledgement against the summed cardinality.
- `insertContainers( key, bitmap )` is the one-call path for a bitmap.

**The note that the gate cannot run here was wrong.** This host has a JRE but
no `javac`, so `./gradlew build` fails on the toolchain. In an
`eclipse-temurin:21-jdk-jammy` container, as the host user, with a scratch
`GRADLE_USER_HOME`, the module gate runs in 32 s. `scripts/gate-java.sh`
covers the live half, as it always has.

**Unit layer:** an independent `PayloadDecoder`, written from the
storage-format table, reads bitmaps as `u64` words where the encoder writes
flat bytes. A seeded sweep of 3000 chunks checks four things:
- every chunk round-trips;
- the chosen size is the smallest viable one;
- each kind appears more than 100 times;
- there are more than 100 multi-interval runs.

The fake Flight server now decodes container batches with that decoder and
acknowledges what it decoded, not the cardinality column. Five encoder
sabotages each fail the sweep, among other tests:
- a big-endian array;
- a run length off by one;
- a reversed bitmap bit order;
- a cardinality off by one;
- a mid-loop run write wrong for multi-interval runs only.

The last one at first failed only `ContainerChunkTest`, because the client
test's run chunk had a single interval. It has two now, and the sabotage fails
that test too.

**Live layer:** `LiveDaemonCheck` writes key 7005 with an array, a bitmap, a
two-interval run, and a chunk at prefix `2^20`, whose ordinals are above
`2^32`. `client.py` asserts four things:
- the kinds, `[0, 1, 2, 0]`, so the section cannot pass without each layout
  on the wire;
- the acknowledgement in ordinals;
- the version advanced;
- the whole set read back through the Rust client.

A payload whose cardinality column says 3 for two values is refused as
`INVALID_ARGUMENT`. That was a guess when written, and the run confirmed it.

**The live sabotage is the finding.** With the bitmap's bit order reversed in
the tree, the server accepted the batch. Each byte keeps its popcount, so the
declared cardinality matched, the acknowledgement matched, and a different set
was stored. Only `flight_get( f, E ) == sorted( epsilon )` failed. No count,
acknowledgement or validation check can catch a valid payload of the wrong
set: an independent read-back is the only check, and the scenario has one.
The unit layer caught the same sabotage through the independent decoder,
which reads bits in the documented order.

The image `yesno-e2e:local` built for that sabotage run contained the broken
encoder. The tree was restored from a scratch copy and compared byte for
byte, and every gate rebuilds the image from the tree. Still open: no Java
caller in the tree bulk-loads through this client, which was the entry's own
question about whether the work was needed.

## 2026-10-27: Two follow-ups to the wall-clock runner limit -- a gap it opened, and the same bound one level up

**The deep gate depended on the old meaning, and the first survey missed
it.** The 2026-10-27 change made `yesno-e2e`'s limit wall-clock. It was
justified by checking every caller that passes `--timeout`. Three deep-gate
steps, in both `scripts/gate.sh` and the weekly CI job, pass none and so take
the 120 s default:
- the two full-corpus `aged_state.py` runs;
- `wal_size.py`.

Under interpreter-only time those could never reach 120 s. Measured in
release on the gate host:
- 28.2 s and 42.4 s for the two `aged_state.py` runs;
- 0.1 s for `wal_size.py`.

So nothing failed, but under 3x headroom on one host is not the "cannot fail
on a slow runner" that the CI step's own comment promises. Both `aged_state`
lines now pass `--timeout 600`, in both files. `check-gate-parity.py` still
agrees.

**The same unboundedness one level up: libtest has no timeout.** The test
harness reports a test "running for over 60 seconds" and goes on waiting,
which is how `tls_reload` held a gate for 11 hours. CI was never exposed,
because every job has a `timeout-minutes`. The local gate was. `gate.sh` now
sets cargo's target runner for the host triple to `timeout --foreground
--kill-after=60 1800`, so every test, bench and example binary it runs has a
bound. Probed on a scratch crate with one test sleeping 600 s under a 65 s
bound:
- the run ended at 65 s;
- cargo's error named the binary, with exit status 124;
- libtest's "has been running for over 60 seconds" line named the test.

**`--foreground` was chosen deliberately.** Without it, `timeout` moves the
binary into a process group of its own. A Ctrl-C on the gate then no longer
reaches the binary, which keeps running for up to the bound, holding memory on
a host that has already been OOM-killed this week. With `--foreground`, a
timeout kills the binary but not processes it started. That cost falls only on
a run that has already failed.

The limit is 1800 s against a slowest routine-gate binary of 87 s. The
sanitizer steps run under it too, and how long ThreadSanitizer's
`concurrency` suite takes there is not measured. `YESNO_GATE_BINARY_LIMIT`
raises it, and a runner the caller already set is left alone.

## 2026-10-27: `java_client` and the search verbs wait under the scenario deadline

**The wall-clock limit reached only `fixture.rs`.** The earlier entry today made
the fixture's process verbs kill their child at the scenario deadline, and
named five families that spawn children of their own outside it. Two of them
run in gates this host can drive, and both had a wait with no bound at all.
- `java_client` ran the Java driver with a bare `Command::output()`.
  `LiveDaemonCheck` passes no `CallOption` timeout, so a `yesnod` that stops
  answering held the verb, and `gate-java`, forever.
- In the search family, `wait_http` polls readiness with `curl -fsS` and no
  `--max-time`. An engine that accepts the connection and never answers holds
  that one `curl`, and the `START_TIMEOUT` loop around it is never checked
  again. The plugin builds, the archive download, `tar`, the installer and every
  index and query `curl` were unbounded too.

**What changed.**
- `fixture.rs` exposes the capture-to-tempfile wait it already had as
  `output_by`, makes `run_to_exit` crate-visible, and adds a
  `FixtureState::deadline` getter.
- `java_client` runs the JVM through `output_by`.
- The search `Config` carries the deadline. `prepare_artifacts`, the image
  build, has none. `checked_status` uses `run_to_exit`, so build output still
  reaches the console. `curl_output` uses `output_by`.
- Each readiness probe is bounded by the earlier of `START_TIMEOUT` and the
  scenario deadline, the same shape as `wait_ready`'s probe.
- One behavioural change outside a hang: `checked_status` children now get a
  null stdin where they used to inherit one. Gradle, `tar`, `curl` and the
  installer, which runs with `--batch`, do not read it.

**Tests, each sabotaged.**
- `javaclient::a_driver_that_never_exits_is_killed_at_the_deadline` drives
  `/bin/sleep 30` under a 300 ms deadline. With the deadline replaced by `None`
  it ran 30.02 s and failed.
- `search::a_silent_engine_fails_readiness_at_the_deadline` gives `wait_http` a
  `TcpListener` that never accepts, so the kernel completes the handshake and
  nothing replies, with a 1 s deadline. It passes in 1.1 s. With the probe's
  deadline replaced by `None`, it was still running when an outer 60 s
  `timeout` killed it, and no `curl` or `sleep` was left behind.
- `a_driver_that_exits_is_parsed_as_before` covers the ordinary path through
  `drive`.

**Still outside.** The aws, cloud, operator and filesystem families do not see
the deadline. Some of their waits have timeouts of their own, and some are bare
`wait()` calls, for example `cloud.rs`'s streamed command runner. Those gates
need AWS, kind or privileged Docker and were not run here. The gate-level
binary bound from the previous entry does not reach them either, because they
run under their own scripts.

## 2026-10-27: Every connection `yesnod` accepted kept Nagle on, and the 2026-10-02 caution did not reproduce

**Found by measuring standby readiness, the half of
`where-follower-boot-time-actually-goes-is-unmeasured` that was still open.**
A scratch scenario timed `srv_launch` of a standby to its first complete pass,
which is exactly where `initial_sync_complete` and so `/readyz` flip. Release
build, five reps per cell, 20 000 ordinals over 997 keys:
- 1 shard 126-203 ms, 2 shards 176-329, 4 shards 478-557, 8 shards 914-1112,
  16 shards 1836-2427: about 125 ms per shard.
- The same whether the data was in the base image, all in WAL catch-up, or
  absent, and whether the standby served reads.
- CPU was 1.7 s of 15.6 s wall clock, so it was waiting, not working.

**The cause was a socket option, not replication.** A standalone crate under
`.agents-workspace/tmp/boot-probe/crate` served a real `LeaderService` and timed
each call of `one_pass`'s sequence through the real `FollowerClient`. It
reproduced about 120 ms per shard. `fetch_manifest` took 42-50 ms and each empty
`catch_up_shard` 43-52 ms. Setting `TCP_NODELAY` on the accepted sockets alone
took 4 shards from 447-494 ms to 72-81 ms and 16 shards from 1826-1992 ms to
434-583 ms. tonic documents that `tcp_nodelay` is ignored under
`serve_with_incoming`, and every listener the daemon owns goes through
`tls::serve_router`, which hands tonic already-accepted streams on both its
plaintext and TLS arms. The client side was never the problem:
tonic's `Endpoint` defaults to nodelay on. That Nagle meeting the client's
delayed ACK is the mechanism is inferred from the 40 ms and from the
intervention working. The frame sequence was not traced.

**It was on every Flight read, not only on replication.** Against the daemon's
own listener, `flight_get` of a three-ordinal key took 42.0 ms p50, 40.9 to
43.0, against 0.4 ms for the unary `flight_info`. With the fix it took 0.3 ms.

**The fix.** `serve_router` applies `no_delay` to each accepted connection,
through a new `incoming_plain` on the plaintext arm and before the handshake on
the TLS arm. A refusal is logged at debug and the connection kept. Two unit tests
in `tls.rs` accept one real connection per arm and assert `nodelay()` on the
server's own socket. With `no_delay` made a no-op, both fail. With only the TLS
arm's call removed, only the TLS test fails.

**This contradicts a recorded caution, so it was re-tested first.**
`LTM/contiguous-dense-span-extents-plan.md`, 2026-10-02, found the same cause on
a scratch Flight server and changed no production socket. Its NODELAY arm showed
a roughly 200 ms mode, with host-wide retransmits rising from 13 to 368. The same
experiment shape against the daemon's listener: 8 MiB `do_get`s of 1 048 576
ordinals, sequential, `nstat` deltas around each run:

| Arm | Requests | +30 ms over p50 | +150 ms over p50 | p90 | Retransmits | Timeouts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Nagle | 300 | 96 | 0 | 77.9 ms | 9 | 0 |
| NODELAY | 300 | 0 | 0 | 37.2 ms | 8 | 0 |

Two earlier 100-request rounds agreed: 44 and 36 slow with Nagle, 0 and 0 with
NODELAY, at most 5 retransmits in any run. The Nagle arm's 96 of 300 matches the
earlier 97 of 300, so the setup is comparable. The 200 ms mode did not appear.
**What this does not cover:** TLS, concurrent clients, a non-loopback network,
and that session's Arrow resolution. The earlier counters were system-wide, so
whatever else that host was doing is not excluded either.

**Standby readiness with the fix**, same scenario: 1 shard 25-50 ms, 4 shards
100-151 ms, 16 shards 653-984 ms. What is left at 16 grows faster than linearly.
`bootstrap_shard` opens with `check_leader`, which calls `Status`, and the
leader's `Status` calls `log_end_lsn` for every shard. Traced, each of those
reads the shard's superblock, lists the directory and reads its WAL header. So a
bootstrap of S shards does S times S of that work. In the probe that
was 115-160 ms of bare `Status` calls at 16 shards. The per-shard `fsync`s are
about 20 ms: the image 13 ms, the directory 3.6, the WAL 3. Neither is changed
here.

**Not changed:** the harness's own in-process Flight and replication servers,
in `yesno-e2e`'s `flight.rs`, `repl.rs` and `fixture.rs`, and the servers in
tests. They use bare `TcpListenerStream` and still pay 40 ms per streamed
response. That only costs gate time, and it is filed.

## 2026-10-27: The follower's fence asked the leader to walk every shard, once per shard

**The remainder after the Nagle fix, and it was not only a boot cost.** Filed an
hour earlier as `status-runs-once-per-bootstrapped-shard-and-reads-every-shard`.
`check_leader` opens `bootstrap_shard`, `catch_up_shard` and `apply_shard_into`,
so a steady-state pass makes a `Status` call per shard, not only a bootstrap.
Each of those made the leader compute `end_lsn` through `log_end_lsn` for every
shard, which is a superblock read, a directory listing and a WAL header read,
traced. The fence reads only `db_uuid` and `term`, and `one_pass`'s own
`Status` reads only `shard_count`. Measured with the standalone probe: one
`Status` costs about 0.6 ms per shard on the leader, 44 ms at 64 shards, so a
64-shard bootstrap and catch-up spent about 2.8 s of the leader's time on log
ends nobody read. An idle 64-shard follower would cost the same every pass.

**The change: an additive request flag.** `StatusRequest` gains `bool
omit_end_lsn = 1`, and `LeaderService::status` leaves `end_lsn` empty when it is
set. The fence and `one_pass`'s shard-count probe set it. Every other caller
sends `StatusRequest::default()` and gets the full response as before: the
sidecar, the seed, base backup, the control plane, the harness and the tests.
Prost makes `StatusRequest {}` stop compiling once the message has a field,
which is the whole churn. Compatibility in both directions:
- a leader that predates the field ignores it and fills `end_lsn`, which these
  callers never read;
- a follower that predates it never sets it.

**The fence is unchanged.** Every call still fetches a fresh identity and term
from the leader, so this does not settle, or need, the per-bootstrap-fence
decision in `follower-bootstrap-from-the-leader-is-serial-across-shards`. What it
loses is one incidental check: a leader whose WAL catalog cannot be read no
longer fails `Status` for these callers. The next `subscribe` on that shard
still fails.

**Measured.** Probe totals, release, NODELAY on, three runs each:
- 4 shards about 85 ms to 77-78 ms;
- 16 shards 536-645 ms to 292-312 ms;
- 64 shards 6981-7810 ms to 1268-1306 ms.

At 64 shards catch-up went from about 45 ms per shard to 2 ms. Standby readiness
through the real follower loop, the harness scenario, five reps:
- 4 shards 75-101 ms, from 100-151 after the Nagle fix and 478-557 before both;
- 16 shards 301-353 ms, from 653-984 and 1836-2427;
- 64 shards 1187-1316 ms. That count was not run before.

**Test.** `a_follower_never_asks_the_leader_for_log_ends_it_does_not_read`, in
`replication_steady_state.rs`, serves a `LeaderService` behind a delegating
wrapper that records every `StatusRequest`. A follower bootstraps and catches up
four shards, and the test asserts at least eight `Status` calls were seen and
none asked for `end_lsn`. It then asserts the leader honours both forms. Each
half was sabotaged:
- with the fence sending `omit_end_lsn: false`, it failed with "asked for
  end_lsn in 9 of 9 Status calls";
- with the leader ignoring the flag, it failed on `lean.end_lsn.is_empty()`.

`one_pass`'s single per-pass call is not covered by that test, because the test
drives `FollowerClient` directly. It is one call per pass rather than one per
shard.

## 2026-10-27: The harness's own Flight and replication servers set `TCP_NODELAY` too

Follow-up to the daemon fix earlier today, filed as
`the-harness-and-test-flight-servers-still-run-with-nagle`. The harness's
in-process servers in `fixture.rs` (the Flight fixture the PostgreSQL and MySQL
gates use), `flight.rs` (`flight_serve`) and `repl.rs` handed tonic a bare
`TcpListenerStream`. A scratch scenario timing 40 `flight_get`s of a
three-ordinal key against `flight_serve` measured 42.0 ms p50, 40.9 to 42.8,
before the change, and 0.8 ms p50, 0.2 to 1.4, after it.

**Repeated rather than shared, on purpose.** `fixture.rs` is compiled by Bazel
into `fixture_host`, which links `yesno-core`, `yesno-flight` and
`yesno-plugin` but not `yesno-server`, and its BUILD file says why. So the
accept helper is `fixture::incoming_nodelay`, about ten lines, and `flight.rs`
and `repl.rs` call it. The daemon's copy stays in `tls::serve_router`.

**Test.** `fixture::accept::a_harness_server_connection_is_served_without_nagle`
accepts one connection through the helper and asserts `nodelay()` on the
server's end. With `set_nodelay(false)`, it fails.

**Gates.** `gate.sh` passed with 3486 tests. `gate-pg.sh` passed, and its two
`//e2e/postgresql:regress` invocations took 65.5 s and 58.5 s against 81.2 s and
73.2 s in the previous run today. That is one run each on a host doing other
work, so it is a direction, not a measurement.

**Still on Nagle:** the servers built inside the `yesno-flight`, `yesno-server`,
`yesno-tantivy` and `yesno-server-utils` integration tests. They cost test time
only, and no measurement in this repository times through them.

## 2026-10-27: `one_pass`'s per-pass `Status` is now covered by the same recorder

The entry on the follower's fence left `one_pass`'s own call uncovered, because
`a_follower_never_asks_the_leader_for_log_ends_it_does_not_read` drove
`FollowerClient` directly. The daemon's loop sends one more `Status` per pass, to
learn the shard count, and that call does not go through `check_leader`.

The test now has a second phase. It starts `yesno_server::follower::start` against
the same recording leader with a fresh directory, waits for two completed passes
(the bootstrapping one and a steady-state one), stops the node, and asserts that
none of the `Status` calls recorded during that phase asked for `end_lsn`. It also
asserts at least `2 * SHARDS + 2` calls were recorded, so the assertion is not
vacuous. The phase adds about one poll interval to the test, which runs in 2.2 s.

Sabotage: with `one_pass` sending `omit_end_lsn: false`, it failed with "the daemon
asked for end_lsn in 2 of 16 Status calls", one per pass. The source was restored
by a cmp-verified copy. `gate.sh` passed, 3 486 tests, 0 failed. The test count is
unchanged because an existing test was extended. `gate-pg.sh` was not run, since
only a `yesno-server` integration test changed and Bazel does not build that crate.

## 2026-10-29: The integration-test servers keep Nagle, measured

This closes the remaining half of `the-harness-and-test-flight-servers-still-run-with-nagle`.
The in-process servers built by the `yesno-flight`, `yesno-server`, `yesno-tantivy` and
`yesno-server-utils` integration tests (13 files) still hand tonic a bare
`TcpListenerStream`, so their accepted sockets keep Nagle on.

**Construction.** I patched the two slowest affected binaries, `yesno-flight`'s
`tests/client.rs` and `tests/roundtrip.rs`. Each accepted socket got
`set_nodelay(true)`, by wrapping the stream in
`tokio_stream::StreamExt::map(..., |accepted| accepted.inspect(|stream| drop(stream.set_nodelay(true))))`.
I then ran `cargo test -q -p yesno-flight --test client --test roundtrip` five times
per arm on a warm build and read libtest's `finished in`.

| Arm | `client.rs` | `roundtrip.rs` |
|---|---|---|
| Nagle (as committed) | 2.04-2.14 s | 1.32-1.53 s |
| `TCP_NODELAY` | 1.88-2.02 s | 1.23-1.32 s |

**Reading.** These tests are dominated by their own work, not by the 40 ms stall on
streamed responses. All 13 files together take about 10 s and run in parallel inside
the gate, so the whole change would save well under a second. No measurement fixture
times a call through any of these servers, so nothing reported is distorted by the
stall either.

**Decision.** Not applied, and the probe was reverted by a cmp-verified copy. Thirteen
edited test files buy too little. The TODO entry is closed with the one-expression recipe,
in case a timing fixture ever goes through one of these servers. No compiled code
changed, so no gate was run.

## 2026-11-05: A channel snapshot released during an abort could wait on a silent server for ever

Found by reviewing `de5d42a` ("Honor cancellation and deadlines across clients and
scenarios"). That change runs `CHECK_FOR_INTERRUPTS` every 50 ms while the channel
client waits, so a cancel or a terminate can end a wait on a server that has
fallen silent. One wait it cannot end is a release.

**The path.** `fdw::modify::xact_callback` calls
`transport::channel::release_transaction_pins` on `XACT_EVENT_ABORT`, and that
drops every pinned `Snapshot`. `Snapshot::drop` sent `SnapshotClose` through
`Connection::request` and waited for the answer with no limit. PostgreSQL's
`AbortTransaction` holds interrupts off around its callbacks, so the hook's
`check_for_interrupts!` does nothing there. Against a hung `yesnod`, a backend
whose transaction aborts while it holds a pin on a connection the cancelled
request did not use would therefore wait in its abort with nothing able to end
it, `pg_terminate_backend` included. A cancelled request poisons its own
connection, and the drops already skip a poisoned one, so this needs a pin on a
second connection, for example a REPEATABLE READ pin from an earlier statement
followed by a request on a fresh connection that times out. The same wait was
unbounded before `de5d42a` too. **This is by reading PostgreSQL's abort path, not
demonstrated in a backend.** The client-level hang is demonstrated.

**A second hazard on the same path.** A hook that did raise inside a `Drop` would
be unwinding out of a drop, and if that drop is itself part of an unwind, Rust
aborts the process, which makes the postmaster restart every session.

**The fix, in `yesno-channel`.** `Snapshot::drop` and `LaneCursor::drop` go
through a new `Connection::release`. It waits at most `RELEASE_WAIT` (2 s), runs
no hook, and when it gives up it marks the connection `abandoned`. The answer
may still arrive and would pair with the next request, so every later request
on that connection fails with the existing "abandoned partway" error, and
`Client::is_broken` reports it. `ChannelTransport::client` in `yesno-pg` already
reconnects a broken client. The server frees what the release named when the
connection closes. `wait_until` gained an optional deadline and an optional hook
to support this, and `Waiting` polls when it has either.

**Test.** `releasing_a_snapshot_on_a_silent_server_gives_up_and_breaks_the_client`
uses a scripted server that answers one `SnapshotOpen` and then swallows
everything. The client's hook counts ticks and never raises, as in an abort.
- On the unchanged code, the drop hung until the test's 10 s `within` limit.
- Fixed, the drop returns after 2 s with zero ticks, and the client is broken
  and refuses the next request naming "abandoned".
- Sabotaged by not setting `abandoned`, it fails on `client.is_broken()`.
- Sabotaged by passing the hook to the release, it fails on "a release must not
  run the hook".

Both sabotages were restored from a cmp-verified copy. `gate.sh` passed, 3 487
tests, 0 failed. The first run failed in `cargo doc`, because two public doc
comments linked the private `RELEASE_WAIT`; they now say "two seconds".
`gate-pg.sh` passed.

**Noted, not changed.** A blocking write after `POLLOUT` can still block for the
rest of a frame larger than the socket's free buffer, without the 50 ms tick, if
the server has stopped reading. Inside PostgreSQL this is ended anyway, because
every interrupt arrives as a signal and a Unix stream `write` that has made
progress returns its partial count on a signal, after which `write_all` polls
again and the hook runs. So the comment's "every 50 ms" is true of every read and
of every wait for write space, but not of a write already in progress. A
non-blocking socket would make it literally true. It was left as is, because it
needs a frame larger than the free send buffer and a server that has stopped
reading, and even then a signal ends it. How large a frame `max_writes` allows
was not checked.

## 2026-11-05: The release hang is now demonstrated in a PostgreSQL backend, and gated

Follow-up to *A channel snapshot released during an abort could wait on a silent
server for ever*, which said the backend half was known only by reading
PostgreSQL's abort path. It is now a `gate-pg` assertion.

**The construction.** The harness's in-process `ChannelFixture` holds every reply
while a file named `mute` exists in its directory. Requests are still read and
handled; only the answers wait, until the file goes or the fixture stops. The new
`postgres.py` step creates a `muted_channel` server and a foreign table on key 42,
then runs one psql session under `/usr/bin/timeout 60`:
1. `BEGIN ISOLATION LEVEL REPEATABLE READ`, then `SELECT count(*)`, which
   publishes a pin to `PINS`;
2. `\! /usr/bin/touch <mute>`, between statements, because no verb can run while
   psql does;
3. `\timing on`, then `ROLLBACK`;
4. `\! /bin/rm -f <mute>`, then the same `SELECT count(*)` again.
After the session the scenario removes the file itself, so a backend still waiting
is freed whatever happened.

It asserts that the session was not killed at 60 s, that the `ROLLBACK`'s timing is
1 900-10 000 ms, and that both reads answered 10. The timing bound is what keeps it
from passing vacuously. A pin that was never taken, or a mute that never took, gives
a fast `ROLLBACK`, and the first run proved that: the sandbox's `\!` shell has no
`PATH`, `touch: not found` muted nothing, and the step failed on "the ROLLBACK took
0 ms" rather than passing. Both commands now use absolute paths.

**Results.**
- With `yesno-channel/src/client.rs` put back to its pre-fix version, the session
  was killed at 60 s, failing with "a ROLLBACK releasing a channel pin waited 60 s
  on a server that stopped answering". `postgres.py` took 64 950 ms against 4 976
  ms otherwise.
- With the fix, `gate-pg.sh` passed. The client was restored from a copy and
  checked equal to HEAD with `git diff --quiet`.
- `gate.sh` passed, 3 487 tests, 0 failed.

**A drive-by fix in the same file.** `checked()` interpolated `{actual}` into its
failure message. `actual` is a global the regression loop assigns later, so a
`checked` failing before that loop raised a `NameError` that hid the label and the
output, and one failing inside it printed the previous fixture's output. It now
prints `out['stdout']`.

## 2026-11-06: The MySQL channel backend answers KILL QUERY, and a silent yesnod no longer holds mysqld's startup

Filed the same day as `the-mysql-engine-cannot-be-interrupted-while-it-waits-on-yesnod`,
after the PostgreSQL interrupt work, by reading. Reproduced first, then fixed. The
Flight backend is not covered and is what remains of that entry.

**Reproduction, in `e2e/mysql/mysql.py`.** `run_backend`'s mysqld setup became
`boot( label, backend_args )` so the new steps could start their own servers.
- **KILL QUERY.** A mysqld on the channel fixture creates a table and fills it, then
  the fixture's `mute` file is created (see the 2026-11-05 entry). A background
  client runs `SELECT COUNT(*)`. Another finds its session in
  `information_schema.PROCESSLIST` and runs `KILL QUERY`, and the scenario gives
  the first client 10 s to end. Pre-fix, it was still running at 10 s. `fx_close`
  killed it, and it had printed nothing.
- **Startup.** A mysqld with `--yesno-backend=channel` pointed at
  `fx_silent_start`'s socket. Pre-fix, its log stopped at "InnoDB initialization
  has ended", with no plugin error and no "ready for connections", because the
  plugin's init was waiting for a greeting.
- The two results are collected and asserted together, so one run reports both.
  The first run asserted at once and stopped at the first.
- **A probe bug, found by the fixed run.** The readiness loop used `mysql_run`,
  which adds `--database=test`, and a fresh server has no such database, so the
  probe could never succeed. The pre-fix startup result rests on the log above,
  not on that probe. The fixed run's log showed "ready for connections" about
  10.3 s after start while the probe still failed. The probe is now a plain
  `SELECT 1`. The corrected probe was not re-run against the pre-fix code.

**The fix.**
- `yesno-channel`: the wait hook is now `WaitHook = Arc<dyn Fn() + Send + Sync>`,
  so it can carry state. `connect_waiting` keeps its `fn()` signature. The new
  `Client::connect_with( path, name, hook, handshake_within )` bounds all three
  handshake waits (the first byte with its descriptor, `ServerHello`, and the
  hello's `Done`) and fails with `io::ErrorKind::TimedOut`.
- C ABI, in `yesno-plugin`:
  - `yesno_channel_open_waiting( path, name, handshake_timeout_ms, should_stop,
    arg, ... )` wraps the C check in a hook. A nonzero result
    `resume_unwind`s an `Interrupted` payload (not `panic!`, which would print a
    backtrace into mysqld's log on every kill). `ffi_call`'s existing
    `catch_unwind` turns it into the new `YESNO_CHANNEL_INTERRUPTED = 6`.
    Unwinding with the connection locked poisons it, which is the existing
    "broken" state.
  - `yesno_channel_is_broken` reports that state.
- `yesno-mysql`:
  - `waiting_session_killed` returns `thd_killed( current_thd )`, null-safe for
    plugin init.
  - `kInterrupted` maps to `HA_ERR_QUERY_INTERRUPTED`, with no message of the
    engine's, so the client sees MySQL's own "Query execution was interrupted".
    `handler::print_error` maps that code to `ER_QUERY_INTERRUPTED` in 8.4,
    checked in the pinned source.
  - The backend's mutex became a `timed_mutex` taken in 50 ms slices that check
    the same flag. A session queued behind a stuck one can therefore be killed
    too.
  - `Enter` reopens the channel when `yesno_channel_is_broken` says so. Before
    this, the channel backend never reconnected at all: a broken or stale channel
    failed every query until mysqld restarted.
  - The handshake limit is 10 s (`kHandshakeTimeoutMs`). On expiry the plugin
    fails to initialize and mysqld starts without the engine.

**Tests.**
- `a_greeting_that_never_comes_ends_at_the_handshake_limit` (`yesno-channel`).
- `a_stop_check_ends_a_request_the_server_never_answers` (`yesno-plugin/tests/cabi.rs`).
  Its scripted server greets, then holds every reply, and the check reads a flag
  through its `arg`. It asserts `INTERRUPTED` within 2 s, `is_broken` reporting 1,
  and the next call refused naming "abandoned". Two sabotages, both restored from a
  cmp-verified copy:
  - Ignoring the check made it hang until `timeout 120` ended it.
  - Mapping the payload to `ERROR` failed it on "expected INTERRUPTED".
- `a_stop_check_ends_an_open_that_is_never_greeted` in `vector_cursor_test.cc`,
  run by `scripts/check-channel-cabi.sh`. It uses a listener that never accepts,
  and expects a prompt "interrupted" from `OpenChannelBackend`.
- The C fixture covers `yesno_channel_open_waiting` on an absent socket,
  `yesno_channel_is_broken` on a null channel, and `INTERRUPTED == 6`.

**Gates.** `gate.sh` passed, 3 489 tests, 0 failed, on a cold `target/` after the
2026-11-05 disk cleanup. `gate-mysql.sh` passed with both new steps green.
`gate-pg.sh`: see the end of this entry.

**Not done.** The Flight backend has no timeout or stop token in
`yesno-flight-c++` and is still unkillable against a silent server. And one shared
connection still queues every session behind a slow one; a kill now ends the
queueing, but a connection per session or a pool would remove it.

`gate-pg.sh` passed after the entry above was written, completing the three gates.

## 2026-11-06 -- The MySQL Flight backend answers KILL QUERY and cannot hang startup

The Flight half of `the-mysql-engine-cannot-be-interrupted-while-it-waits-on-yesnod`,
demonstrated first and then fixed. The channel half is the entry above.

**What the reproduction showed, and one thing it refuted.** `e2e/mysql/mysql.py`
now runs the channel's two legs as functions, `kill_while_muted` and
`start_against_silence`, and runs them against Flight too. Against the unchanged
engine:
- **`flight-held`.** A `SELECT COUNT(*)` waiting on a Flight server that holds
  every request was still running 10 s after `KILL QUERY`.
- **`flight-held-startup`.** mysqld never accepted a connection within about
  30 s. Its log stops after InnoDB init, so the plugin's startup probe was
  waiting.
- **`flight-silent`.** This one did **not** hang, contrary to the TODO's reading.
  Against `SilentFixture`'s endpoint, which accepts TCP and never sends a byte,
  gRPC itself gave up at about 20 s: "connection attempt timed out before
  receiving SETTINGS frame". mysqld then started without the engine. gRPC's
  connect timeout covers silence below HTTP/2, and nothing covers a server whose
  HTTP/2 layer is alive while its handlers are stuck.

**The fixture holds requests, not bytes, for that reason.** The first attempt
muted the Flight fixture below HTTP/2, the way the channel fixture's `Muted` does.
That reproduced the kill hang. But a whole-connection mute at startup is the same
as `SilentFixture`, which gRPC times out. `Held` now wraps the fixture's tonic
service and parks each request while `fx_flight_hold(1)` is in force. The
handshake completes and pings are answered, and only the answers never come.
That is the stuck-yesnod case and the one no gRPC timer ends.

**A Flight call cannot be cancelled from another thread, checked in the Arrow
25.0.1 source.**
- `FlightCallOptions::stop_token` is read only between stream messages, never
  during a blocked read.
- `DoAction`'s `ResultStream` and `DoPut`'s writer expose no cancel.
- `FlightClient::Close` cancels nothing. Its own comment says gRPC offers no real
  close.
- Only `DoGet`'s reader and the async `GetFlightInfo` have one.

So the fix ends the *waiting*, not the call:
- **A worker thread per backend.** Each backend call runs on it. The session
  waits in 50 ms slices that check `waiting_session_killed`, the same check the
  channel uses.
- **Walking away.** A killed session abandons the worker and its client, and the
  next call connects afresh. The abandoned call keeps its client alive through a
  `shared_ptr` and finishes when the server answers. Its result lands in a heap
  slot, never the dead caller's frame.
- **Pinning the library.** On the first abandonment the plugin pins its own
  library, with `dlopen( RTLD_NOLOAD | RTLD_NODELETE )`. A thread still inside
  an abandoned call therefore cannot have its code unmapped by
  `UNINSTALL PLUGIN`.
- **`Apply` aborts rather than commits** if the session stopped waiting before
  the commit was sent. A session already told "interrupted" must not have its
  work published afterwards. A stop during the commit itself is as ambiguous as
  a lost connection.
- **The startup probe has a 10 s limit.** That comes from a new
  `yesno::flight::Client::SetCallTimeout`, applied to that one call only.
  Arrow's deadline covers the whole call, streaming included, so a general limit
  would also cut off legitimate large fetches. A timed-out probe says "did not
  answer in time", matching the channel.
- **The connection mutex is a `timed_mutex`**, polled against the same flag, as
  in the channel backend.

**Also fixed.** `backend_embedded.cc`'s fallback stubs, compiled only when a
remote backend is configured out, still had the two-argument
`OpenChannelBackend` signature that `f380761` replaced. A build without the
channel backend would have failed to link. No gate builds that configuration, so
nothing caught it. A `-fsyntax-only` compile of the file now passes; that is the
only check it had. Also corrected: `backend.h`'s comments, which still said the
Flight `Apply` was a `RemoveMany` and an `InsertMany` rather than one write
transaction.

**Tests.**
- `ACallLimitEndsAWaitOnAnEndpointThatNeverAnswers` in
  `yesno-flight-c++/tests/unit.cc`: a listener that never accepts, a 300 ms
  limit, and an expected `TimedOut` in under 5 s. It was not sabotaged. Without
  the limit, gRPC's own 20 s connect timeout would fail it, on both the
  status-code check and the elapsed-time check. That is reasoned from the
  `flight-silent` measurement, not run.
- The three Flight legs in `mysql.py`, which failed as described above before
  the fix and pass after it.
- **Not covered:** `Apply`'s abort-before-commit path. Reaching it needs a hold
  that starts between `Stage` and `CommitWrite`.

**Gates.** `gate-mysql.sh` passed, four of four steps.

`gate.sh` then passed, 3 489 tests, 0 failed, and `gate-pg.sh` passed, completing
the three gates. The first `gate.sh` run failed one test that this change does not
touch: `a_gap_is_taken_between_shards_and_not_by_the_default_path` in `yesno-core`,
whose plain checkpoint took 1.77 s against the staggered one's 1.43 s. Run alone it
passed three times in about 0.35 s, and the full rerun passed. That reads as fsync
stalling under the suite's own parallel load, minutes after a MySQL image build on
the same disk. The test's bound was not changed.

## 2026-11-06 -- A MySQL write killed before its commit is gated not to land

The entry above left `Apply`'s abort-before-commit path untested. It also said
the test needed a hold that starts between `Stage` and `CommitWrite`. **That was
the wrong place.** A hold there parks the commit after it was sent, and a kill
then leaves the outcome unknown, which is the case the code documents rather
than the one it guards. The guard runs when `Stage` returns. So the test holds
`Stage` itself, kills the session while it waits, and then lets it go.

**The fixture.** `Held` now parks one method's requests as well as every
request.
- `fx_flight_hold_method("DoPut")` holds only staging. `BeginWrite`,
  `CommitWrite` and `AbortWrite` are `DoAction`s, and they pass.
- `fx_flight_hold_counts()` returns `parked`, the number of requests waiting
  right now, and `answered`, the number the service has answered since the
  fixture started.
- `fx_flight_hold(0)` releases both kinds of hold.
- A guard decrements `parked` however a wait ends, including when a client
  drops the request.

**The leg.** `flight-held-stage` in `e2e/mysql/mysql.py`:
1. Fills key 2001 with three ordinals.
2. Holds `DoPut` and starts an autocommit `INSERT ... VALUES (4)` in the
   background.
3. Waits until `parked` is 1, so the kill lands on the wait rather than on a
   guess about timing.
4. Runs `KILL QUERY` and expects "interrupted".
5. Releases the hold.
6. Waits until `answered` has grown by 2. Those two answers are the stage and
   whatever came after it: the abort, or the commit this leg exists to catch.
   A count taken any earlier could see 3 before a late commit lands, and pass
   for the wrong reason.
7. Expects the count to be 3.

**Demonstrated before trusting it.** With the `abandoned` check in
`backend_flight.cc` disabled (`false &&`), `gate-mysql.sh` failed on this leg
alone: "a write killed before its commit was sent took effect after the server
let it go; the count is 4 rather than 3". Every other interrupt leg passed in
the same run. With the check restored, `gate-mysql.sh` passed.

**Still unknown by design.** A kill that lands while the commit itself is in
flight leaves the outcome open, as a dropped connection would. Nothing tests
that case, because no single answer would be the right one.

## 2026-11-07 -- osv-scanner joins CI, as its own workflow

`.github/workflows/osv-scanner.yml` runs Google's `osv-scanner-action`
reusable workflows, pinned to `b1d267aea5211fa648d9d442fa64b90dbdcbdd36`. That
is the commit the annotated tag v2.7.0 points to, resolved through the GitHub
API. It is the first third-party action in the repository. `ci.yml`'s header
had said why it uses none, and now points at this file as the exception.

**The scan ran before the workflow was written.** I ran the action's own image,
`ghcr.io/google/osv-scanner-action:v2.7.0 --recursive ./`, over a
`git archive HEAD` export, so that untracked scratch under `.agents-workspace/`
could not count.
- **It read six lockfiles:** the workspace `Cargo.lock` (708 packages),
  `yesno-pg` (233), `yesno-c` (56), the fuzz crate (36), `uv.lock` (19) and
  `go.mod` (15).
- **It found 61 known vulnerabilities in 33 packages,** 12 of them High, and
  exited 1.
- **It cannot see two sources:** `MODULE.bazel.lock` and the Gradle builds.
  It reported the `third_party/` directories as holding 0 packages.

The breakdown is in TODO `the-lockfiles-carry-61-known-vulnerabilities`.

**That number decided the shape.** A failing job in `ci.yml` would have blocked
every release, because `release.yml` calls `ci.yml` as its gate. The SARIF
upload needs `security-events: write`. A called workflow cannot hold more
permission than its caller grants, so putting the upload there would also have
meant changing what `release.yml` grants. So the scan got its own workflow:
- **Pull requests:** `osv-scanner-reusable-pr.yml` fails only on what the PR
  introduces. Uploads are skipped for fork PRs, whose token is read-only.
- **`main`, the Monday timer and dispatch:** the full scan runs with
  `fail-on-vuln: false` and fills Security > Code scanning.

The top-level `permissions: {}` gives each job only `actions: read`,
`contents: read` and `security-events: write`, which the reusable workflows
require. No secrets are passed.

**One finding about the scanner itself.** `rustls` 0.21.12, `rustls-webpki`
0.101.7 and `h2` 0.3.27 are in `Cargo.lock` only through
`aws-smithy-http-client` 1.0.6's legacy hyper 0.14 path. `cargo tree -i`
cannot find `rustls` 0.21.12 under any feature set or target. osv-scanner reads
the lockfile, not the build graph, so a locked-but-unbuilt package counts the
same as a built one. Some of the 61 may never be compiled into anything.

**Verified locally:**
- actionlint 1.7.7 passes on `osv-scanner.yml` and on the edited `ci.yml`.
- `check-gate-parity.py` and `check-msrv-consistency.py`, the two scripts that
  read workflow files, still pass.

**Not verified:** the workflow has not run on GitHub. As with `ci.yml`, its
first run is the test of the file. No compiled code changed, so the gates were
not run.

## 2026-11-29 -- The weekly failover drill had not run since September

The `deep` job in `ci.yml` failed on every weekly run that GitHub still lists:
2026-09-13 to 2026-11-29, apart from two cancelled runs. Two runs failed
elsewhere: the aged-state measurement on 11-01, and several jobs at once on
10-04. Every other failure was the same step, the two-node failover drill. That
step built `cargo build --release -p yesno-server`, but `yesnoctl` is the binary
of `yesno-server-utils`. So `yesno-server/dist/two-node.sh` stopped at its own
check, "target/debug/yesnoctl not built", before starting a process. The
script's header had always given the right command, with both crates. The step
now builds both.

**Nothing recorded the failure.** TODO had no entry for it. A red weekly run
looks the same whichever step fails, and this one failed in seconds after
twenty minutes of sanitizers. So the job reported failure every Sunday, and
nobody read which step.

**The drill was run locally before trusting the fix.** I made a fresh release
build of both crates and ran the script, with `WORKDIR` under
`.agents-workspace/tmp/drill/`. It exited 0 and went through every stage:
certificates, both configurations, ingest of 5 000 pairs, the standby
following, a live write reaching it, certificate rotation, a replica refusing
writes, promotion to term 1, and a write accepted after it.

Two error lines in its output are deliberate:
- **`yesnoctl checkpoint` refused for `app`.** This is the drill showing that a
  writer credential gets permission denied on an admin call. It is run under
  `|| true`, so the drill shows the refusal but does not check it.
- **"TLS reload refused".** This comes from the truncated certificate the
  rotation stage writes on purpose.

**Not verified:** the fixed step has not run on GitHub. The next Sunday run, or
a `workflow_dispatch` with `run_deep`, is its test.

## 2026-11-30 -- A TODO sweep: dependency fixes, S3 reclamation, and a latent pgrx build failure

A `tackle-todos` sweep with sonnet subagents. Of 54 open entries, three were
copies kept for provenance under entries already closed, but still marked open.
They are now unmarked. Of the rest, three could be worked on this host without
a design decision, special hardware or cloud. The maintainer chose two of them.
The third, peer expression errors reported as engine faults, needs a public API
decision and was not dispatched. The 14 TODO comments in `yesno-core` all point
back at TODO.md entries and add no separate work. Each unit ran alone, because
both trigger Bazel-built gates.

**Dependency upgrades (`the-lockfiles-carry-61-known-vulnerabilities`, narrowed).**
One subagent, then three follow-ups by hand. Every upgrade stayed within semver
and went one package at a time with `cargo update -p ... --precise`. `get-size2`
is still 0.10.1.
- **The count:** on the same day's advisory database, osv-scanner v2.7.0 went
  from 83 known vulnerabilities in 45 packages to 34 in 19. The database had
  grown since 2026-11-07, which is why the starting number is not 61.
- **The upgrades:** what moved is listed in the TODO entry.
- **What did not move:**
  - **Manifest pins:** `aws-sdk-ec2` and `aws-sdk-ecs` are pinned with `=` in
    their manifests, which is a decision this sweep did not make.
  - **Major jumps:** the major or 0.x-minor jumps were left out of scope.
  - **No fix exists:** the unmaintained crates, and the advisories with no
    fixed version.
- **Go:** `go.mod`'s `go` directive rose from 1.25 to 1.26. CI's `setup-go` reads
  that file, so CI follows it.
- **Verification:** the subagent's Go gate printed `(cached)`. It was rerun
  with `GOFLAGS=-count=1`, interoperability step included, and passed.

**The pgrx finding.** The second unit's agent could not build the E2E image.
It bisected the failure to `yesno-pg/Cargo.lock` alone: a `git archive HEAD`
copy built, and the same copy with only that file swapped in failed.
- **Which change:** the one that mattered was mine, a follow-up bump of `url`
  from 2.5.8 to 2.5.9.
- **Why it matters:** `pgrx-pg-config` depends on `url`, so the bump changed the
  inputs of `pgrx-pg-sys`'s build script. That forced a real bindgen run where
  Bazel had been serving a cached one, and the real run cannot find the
  PostgreSQL 17 server headers.
- **The workaround:** with `url` back at 2.5.8 in `yesno-pg` only, the image
  built and every image gate passed.
- **What it suggests:** the PostgreSQL build may be unreproducible from a cold
  cache. That is unverified and is now its own TODO entry,
  `the-pgrx-bindgen-step-fails-when-its-build-script-reruns`.
- **The lesson:** "the gate passed" said nothing about whether a pgrx rebuild
  works. The first agent's `gate-pg` passed on a lock that had not yet touched
  anything under `pgrx-pg-config`.

**S3 reclamation (`archive-reclamation-conditional-store-coverage`, closed).**
- **The scenario:** `e2e/filesystems/archive_reclaim.py`, with seven harness
  additions in `yesno-e2e/src/filesystems.rs` and Winterbaume moved from 0.2.6
  to 0.2.11. Both release sums were checked against a local `sha256sum`.
- **What it asserts:** objects are counted through S3 before and after a sweep.
  A sidecar fenced by an overwritten lease deletes nothing and exits
  "fenced by another owner". A new sidecar takes the expired lease by
  compare-and-swap and reclaims. A restore inside the window returns all the
  data, and one at the reclaimed base's time fails loudly.
- **Sabotage:** with the window widened to 86 400 s, the scenario failed at the
  count, so the count is what catches a sweep that deletes nothing.
- **The agent's runs:** it ran in a scratch image without the database
  artifacts, because of the pgrx failure above. One of its two full runs had an
  `lvm.py` failure at `fs_snapshot_wait(0)`, which is unrelated to S3. The
  other passed 5 of 5.
- **The gate:** rerun on the real image after the `url` fix, it passed 5 of 5.

**Gates at the end:**
- `gate.sh` passed, run by the second agent after the last edit it covers.
- `gate-pg.sh`, `gate-mysql.sh` and `gate-filesystems.sh` (5 of 5) passed, rerun
  by hand after the `url` revert.
- The Go client gate passed fresh.
- clippy, `cargo fmt --check` and `cargo check` of `yesno-c` passed.

## 2026-11-30 -- The pgrx failure was a warm-cache defect, not a cold-cache one

A correction to the entry above. It read the `url` breakage as "a cold cache
cannot build PostgreSQL". Four image builds from one `git archive HEAD` copy
showed the opposite. Each build differed from the last in one thing.

| `yesno-pg` lock | Bazel disk cache | `pgrx-pg-sys` build script | Result |
|---|---|---|---|
| unchanged | none | run | pass |
| `url` 2.5.9 | none | run | pass |
| `url` 2.5.9 | warm, shared | rerun, PostgreSQL itself from cache | **fail**, "cannot find .../postgresql/include/server" |
| `url` 2.5.9 | warm, shared | rerun, with the fix below | pass |

The cold rows took the disk-cache variable out of the PostgreSQL step in a
scratch Dockerfile, so the shared BuildKit cache was never pruned.

**The mechanism.** The header of `third_party/postgresql/BUILD.bazel` already
said that `pg_config` reports absolute execroot paths. Bazel writes into the
execroot only what an action declares as input or output. The build script
declared `gen_dir` and `pg_config`, but not the include directory.
- **Locally built:** when PostgreSQL was built locally, its whole install sat
  in the execroot anyway.
- **From the disk cache:** only the declared files were materialized, and
  bindgen's include path pointed at nothing.
- **Why it hid:** it stayed hidden for as long as the build script's own result
  was cached too. Anything that reran the script exposed it: the `url` bump did,
  because `pgrx-pg-config` depends on `url`.
- **`url` itself:** never the cause. `pgrx-pg-config` uses it only to parse
  release download URLs.

**The fix.** New aliases, `pg17_install` and `pg18_install`, name the full
`configure_make` target. `MODULE.bazel` adds them to `pgrx-pg-sys`'s
`build_script_data`, and the comment there carries the measurement.
`yesno-pg/Cargo.lock` is back to `url` 2.5.9. With both in the real tree,
`gate-pg`, `gate-mysql` and `gate-filesystems` (5 of 5) passed. Those gates hit
the cached build-script result from the fixed copy's build, because none of the
script's inputs differ between the two. So the proof that the fix works is the
fourth row above, where the script really reran.

**A second finding, not fixed.** Regenerating `MODULE.bazel.lock` for this
change showed that the committed lock was already badly stale. It is missing
four workspace crates, and every manifest hash differs. Bazel's default
lockfile mode rewrites it silently in each container. That is now TODO
`module-bazel-lock-is-stale-and-bazel-rewrites-it-silently`. This change
leaves the lock as it was, equally stale and no worse.

**Review of the S3 harness, same day.** The new `wal_cap` option added the cap
to the guest's yesnod config by `replacen` on an `interval_secs = 3600` line.
That would have done nothing, without a word, if the line ever changed. The
scenario would still fail in that case, but only as a 180 s wait for a second
base that never comes, with no hint why. `server_config` now returns an error
naming the missing line. The rest of the harness read as sound:
- the S3 listing follows continuation tokens;
- chunked replies are decoded;
- the lease file name `writer.pb` is hard-coded, but a rename would show up as
  a sidecar that is never fenced, which the scenario asserts on.

After the change, clippy and `cargo test -p yesno-e2e` (109 tests) passed, and
so did `gate-filesystems` (5 of 5). Bazel's `fixture_host` does not compile
`filesystems.rs`, so `gate-pg` and `gate-mysql` were not rerun.

## 2026-11-30 -- Triage of five findings from an external load test

The agent building `ultrafastreservation`, a seat-reservation benchmark of yesnod
over Flight against PostgreSQL, MySQL and SQLite, reported five issues. Each was
checked against the code here. No code was changed, and none was reproduced in
this repository.

1. **Ticket leases can wedge every read. Confirmed, high severity.** A lease
   holds a `Snapshot` clone, and a clone shares its reader slot. Leases are swept
   only in `hold()`, after the snapshot is taken. So once leases fill
   `max_readers`, `snapshot()` fails before any sweep, and reads fail until
   restart. That takes only about 137 new versions a second, each read once, for
   30 s. TODO `ticket-leases-can-fill-the-reader-registry-and-wedge-every-read`.
2. **A bare-key ticket is served from the header key. Confirmed.**
   `windowed_source` ignores the key inside `SetExpr::Key`. It is harmless for
   server-minted tickets, and silently wrong for one a client built. TODO
   `a-bare-key-ticket-is-served-from-the-header-key-not-the-expression`.
3. **The WAL is not preallocated.** The mechanism is confirmed, since nothing
   preallocates. The reported 3.4x commit latency is not explained yet, and needs
   a syscall count and a disk baseline before any change. TODO
   `wal-appends-are-not-preallocated-so-each-sync-flushes-file-size`.
4. **No conditional multi-key write.** Already recorded as `no-conditional-write`
   since 2026-09-12. The benchmark's saga-and-compensation workaround is now
   recorded there as demand.
5. **"commit ring is full" reaches gRPC as `Internal`. Confirmed.** It is the same
   `CodecError::Invariant` overloading as
   `a-peers-invalid-expression-is-reported-as-an-engine-fault`, which now also
   names overload. "snapshot registry is full" takes the same path.

**Suggested order:**
- **First, (1):** it is a remote, load-triggered outage with no recovery short of
  a restart, and the fix is local to `yesno-flight`.
- **Then (2) and (5):** both are small.
- **(3):** needs measurement first.
- **(4):** a protocol decision.

## 2026-11-30 -- Three of the external findings fixed, one measured

Following the triage above, each fix was reproduced first.

**(1) The lease wedge.** A new test gives the database 4 reader slots and
leases eight versions, then reads at version 0 after the leases expire. On the
old code it failed at the fifth `GetFlightInfo` with "snapshot registry is
full". The fix has three parts:
- **Every snapshot goes through one helper.** All six snapshot calls in the
  Flight service, `DoGet`, `ListFlights` and the `contains` action included, go
  through `open_with_room`. When the registry is full, it releases expired
  leases, or else the oldest live one, and retries until no lease is left.
  Releasing a live lease is safe: its `DoGet` reopens the version by number.
- **Leases are capped.** `hold()` keeps leases to half of `Db::max_readers()`, so
  they cannot starve the plugin channel or replication on the same database.
- **The TTL is configurable.** It is now `server.flight.ticket_lease_secs`.

The `DoGet` path mattered as well as `hold()`: a client that reads only through
`DoGet`, as the external one ended up doing, would otherwise never trigger a
sweep.

**(2) The bare-key ticket.** A ticket whose header key disagrees with its
bare-key expression is refused with `InvalidArgument`. The expression is the
authority, as the `do_get` comments already said, but the header key also labels
every returned row, so silently preferring either would be wrong. The test was
answered from key 0 before the fix.

**(5) Overload.** Two new `CodecError` variants:
- `ReaderRegistryFull { which }`, raised from both the in-process slot table and
  the shared file registry;
- `CommitRingFull`.

Flight reports both as `RESOURCE_EXHAUSTED`, matching its other caps. The plugin
channel reports them as `UNAVAILABLE`, its retryable code, which MySQL already
labels "unavailable (retryable)". A unit test in each crate pins the mapping.
The peer-expression half of `a-peers-invalid-expression-is-reported-as-an-engine-fault`
is untouched.

**(3) WAL preallocation: measured, not changed.** On ext4 NVMe, an extending
4 KiB `fdatasync` costs 3.53 ms at p50 and an in-place one 1.10 ms. A
single-insert commit costs 3.40 ms, and does exactly one `fdatasync`, confirmed
by `wal_syncs` and by `strace`. The report's 3.7 ms against 1.1 ms is therefore
the whole commit cost, not a part of it. The fix is held for a decision, for the
reason recorded in the TODO entry: the writer equates the log's end with the
file's length.

**Gates.** `gate.sh`, `gate-pg.sh` and `gate-mysql.sh` passed, from a cold cache
after the disk cleanup. `cargo clippy --workspace` passed, and
`check-docs-selfcontained.py` passed after the `docs/operations/configuration.md`
paragraph.

## 2026-11-30 -- WAL preallocation: a commit costs one in-place sync

The external benchmark's third finding, approved for a fix after the
measurement in the entry above.

**Which preallocation.** Four ways of giving a file its length before writing
into it were timed on ext4 NVMe, 500 runs of 4 KiB writes, each followed by
`fdatasync`:

| How the file got its length | p50 |
|---|---|
| plain append (the old WAL) | 3.5 ms |
| `fallocate --keep-size` | 3.6-3.9 ms |
| sparse `set_len` | 3.5 ms |
| size-changing `fallocate` | 3.7 ms |
| real zeros, written and synced first | 1.1-1.2 ms |

Only the last helps. Recording a new size, or the first write into an
unwritten or sparse block, is a metadata change, and `fdatasync` has to
journal it. So the writer writes zeros a chunk at a time (`PREALLOC_CHUNK`,
4 MiB) and syncs them once. Commits then overwrite in place.

**The file is now longer than the log, and three rules keep that invisible.**
- **Open cuts at the last valid record.**
  - Writeback can persist a later record while an earlier one is torn.
  - A new record the size of the torn one then ends exactly where the intact
    later one begins, at the offset its own header names, so a scan would
    accept it.
  - `a_reopen_cuts_a_torn_tail_so_a_later_record_cannot_return` reproduces
    this. With the cut skipped and the old length trusted as already zeroed,
    it failed with versions `[1, 4, 3]`; it expects `[1, 4]`.
  - The writer also never trusts zeros it did not write: it zero-fills from
    its own logical end. So the cut is the first of two guards.
  - Recovery's cut is at or below the open cut, so recovery is unchanged.
- **`rotate` trims before sealing.** A sealed generation's file length is what
  the contiguity check and every reader take as its end, and it stays exact.
- **Readers take the logical end.** The replication leader polls `log_bounds`
  every 50 ms and reads by path, not through the `Db`. A padded end would make
  every caught-up follower look behind, and send it down the branch that
  rereads the whole retained log.
  - **In-process readers** use a registry: each live `WalWriter` publishes
    `( active_base, active_len )` under its canonical path.
  - **The rotation window:** between rotation's rename and the publish, the
    registry still names the old generation, so `catalog` uses it only when it
    agrees with the directory listing. Otherwise it reads the file, which is
    absent or empty in that window, exactly as before.
  - **Readers with no live writer** scan frame by frame through a 1 MiB
    buffer: base inspection, a follower's start-up, and restore.

**Tests.**
- **New:** three writer tests: the bounds, live and scanned; the torn-tail cut;
  and rotation trimming.
- **Changed:** six existing tests used a WAL file's size as its log length, and
  now ask `log_bounds`:
  - two writer tests;
  - the routing test in `db::tests`;
  - the torn-commit and LSN-restart tests in `durability.rs`;
  - the epoch-fence half of the replica test.

  Each asserts what it did before; only the proxy changed. One crash-window
  writer test now trims before its hand-made rename, as `rotate` does.
- **Suites:** the whole `yesno-core` suite passed, and so did 307
  `yesno-server` and `yesno-server-utils` tests.
- **Gates:** `gate.sh`, `gate-pg.sh`, `gate-mysql.sh` and `gate-filesystems.sh`
  (5 of 5, including archive and restore against S3) passed.

**After.** The same harness measured `Db::insert` at a p50 of 1.30-1.41 ms,
p99 3.1-3.6 ms, against an in-place `fdatasync` of 1.30 ms on that run. It is
still one sync per commit. Two costs come with it:
- **Latency:** one zero-fill of 4 MiB plus a sync, inside the append that
  crosses into a new chunk.
- **Disk:** up to 4 MiB of zeros per shard's active file.

## 2026-11-30 -- Triage of the load test's follow-up after 547a0b2

The ultrafastreservation agent rebuilt yesnod at 547a0b2. The lease wedge is
gone, `RESOURCE_EXHAUSTED` retries work, and hold p99 fell from 341 ms to 88 ms
with WAL preallocation. Two items remain. Neither was changed here.

**(A) Commit latency grows with `db.shards`.** Measured there: confirm p50 rises
from 5.0 ms at 1 shard to 14 ms at 32. Reading the commit path found three
mechanisms, one more than the report named:
- **Separate syncs:** each shard's `GroupCommit` syncs alone, so commits on
  different shards never share an `fdatasync`.
- **Sequential syncs:** a multi-shard commit waits for its participants' syncs
  one after another, not in parallel.
- **Coupled visibility:** acknowledgement waits for `visible`, a consecutive
  prefix across all shards, so every commit waits for the slowest other
  shard's sync stream.

The options range from parallel participant syncs, through one durability
round across shards, to a shared WAL, which would be a format and replication
change. They are recorded in TODO
`commit-latency-grows-with-shard-count-because-each-shard-syncs-alone`. The
first step is a harness here that reproduces the curve.
`sync_file_range` with one flushing sync was considered and rejected: it is
unsafe on btrfs and ZFS, where an overwrite changes metadata.

**(B) A conditional multi-key write.** This is the existing
`no-conditional-write`, now with a concrete shape and the measured cost of its
absence: two commit rounds against PostgreSQL's one. Feasible in the engine,
because `changed` is already computed under the participant locks before the
version is assigned. What remains is a wire-protocol decision across five
clients.

The report's observation that yesno sold the most seats at overload, with the
fastest reads, is noted. Nothing to do.

## 2026-12-01 -- Shard-count commit latency: cooperative sync rounds, and a durability question

**Reproduced first.** `.agents-workspace/tmp/shardsync` is a standalone crate
with a path dependency on `yesno-core`. It runs 32 committers for 5 s, half
single-key commits and half four-key batches, against 1, 2, 4 and 8 shards, on
ext4 NVMe. Throughput went 12 807 / 11 929 / 7 467 / 5 563 commits a second,
single-key p50 2.44 / 2.47 / 3.80 / 4.83 ms, and syncs per commit 0.06 / 0.13 /
0.23 / 0.43. That is the external report's curve.

**Three designs, measured against the same binary harness, built from both
trees and run alternately:**
- **A round in which waiters take any shard's sync.**
  - At 8 shards: 9 790-10 157 commits a second, single-key p50 3.2 ms.
  - At 1 shard: 5% slower, and 1 ms worse at p99.
  - At 4 committers: single-key p50 2.9-3.1 ms against 1.8-1.9.
- **A round in which each committer syncs only its own shards.**
  - Indistinguishable from no round. Most committers' shards became dirty
    after the round opened, so they synced directly, which is the old
    behaviour.
  - So the gain is the burst, and the round as a barrier, not the bookkeeping.
- **The kept design: own shard first, then help.**
  - At 8 shards, 32 committers: 10 461-10 705 commits a second; single-key p50
    3.04-3.09 ms and p99 4.93-4.98 ms; four-key p99 5.17-5.29 ms.
  - Against no round: 5 507-5 527 a second, 4.86-4.91, 9.88-9.90, and
    11.18-11.27.
  - At 4 committers: throughput equal; four-key p50 3.5-3.9 ms against 4.5;
    single-key p50 2.3-2.6 ms against 1.75-1.8.
  - At 1 committer: equal or slightly better.
- **One shard bypasses the round,** restoring the baseline there.

Syncs per commit did not change in any variant: the gain is in what each sync
costs, consistent with the block layer merging flushes issued together. No
threads are spawned (the `dispatch` rule), so the waiting committers are the
parallelism.

**Tests.** Two new unit tests in `wal::group`:
- **Many committers:** 8 threads on 4 logs, each waiting for a random subset.
  Every target is durable on return.
- **A target cut away by recovery:** the round must return. With the cut-away
  clause removed from `GroupCommit::covers`, it spun until a 60 s timeout
  killed it. Restored, it passes in 0.02 s.

`gate.sh`, `gate-pg.sh` and `gate-mysql.sh` passed, and clippy is clean.

**A correction, and what it uncovered.** The triage of 2026-11-30 said a commit
is acknowledged only once `visible` covers it. It is not: `commit()` returns
once its own participants are durable. That moves the watermark coupling to
read-your-writes, and it contradicts `wal/recover.rs`. That module argues that
no acknowledged commit can be lost *because* acknowledgement waits for
`visible`. Without that wait, a commit on one shard can return before a lower
version on another shard is durable. A crash between the two then leaves a
gap, and recovery discards the acknowledged commit above it. Not yet
demonstrated; recorded as TODO
`an-acknowledged-commit-can-be-discarded-by-recovery`, with a test plan and the
two candidate fixes. It predates this change, and the rounds neither cause nor
close it.

## 2026-12-01 -- A commit that returned Ok can be lost: demonstrated, and a fix measured

**The demonstration.** `db::tests::a_commit_that_returned_ok_survives_a_crash_before_a_lower_version_is_durable`
uses a test-only hook, `wal::group::test_hold`, compiled under `cfg(test)`. It
holds a commit after its append and before its durability wait.
1. Commit A takes a version on shard 0 and is held.
2. Commit B takes the next version on shard 1, syncs, and returns `Ok`.
3. The test copies the directory at that instant and cuts shard 0's log back
   to what was durable before A. That is what a crash leaves of bytes never
   synced.
4. Recovery of that image does not contain B.

**The first attempt hung, and why is itself a finding.** It held A *inside*
its sync. The sync round is a barrier, so B waited for A's round to close, and
the two waited on each other. So the race is narrower with rounds: it needs A
between its append and its entry into the durability wait. It is not closed,
because a round opened by B lists A's shard as dirty, B takes only its own
shard's sync, and B returns once that one is covered.

**The fix, as an experiment.** `commit` waits for `visible >= version` before
returning. The existing `Db::wait_visible` polls with sleeps backing off to
2 ms, which would add its own latency. So the experiment adds
`VersionOracle::wait_visible_blocking`, a condition variable that `advance`
notifies under the ring lock.

**The test** is rewritten around the property: B must not return while A is
held. Then:
- if B returns, the crash image is taken and must contain B;
- if B is still waiting after 2 s, A is released and both must complete.

It fails without the wait ("version 4 returned Ok ... discarded by recovery")
and passes with it.

**What the wait costs,** against rounds alone, measured in alternating runs
with the same harness:
- **32 committers, 1 shard:** about 2% throughput.
- **32 committers, 4 shards:** 7-15% throughput.
- **32 committers, 8 shards:** 14-24% throughput, and p99 rises from 4.7 ms to
  8.8-9.8 ms.
- **4 committers:** 12-15% throughput.
- **1 committer:** unchanged.

Rounds plus the wait still beat the code before rounds.

**A liveness caveat** must come with the wait. A version assigned and never
resolved, for example a panic between `oracle.begin` and `shard_durable`, would
block every later commit. Without the wait it only stalls `visible`.

The decision is the maintainer's, because it trades throughput for the
guarantee `wal/recover.rs` and ARCHITECTURE already state.

## 2026-12-01 -- Acknowledge only when visible (76f41b1), and the harness that would have caught it

The maintainer chose the fix measured in the entry above. 76f41b1 shipped:
- **The visibility wait:** `WriteBatch::commit` waits for `visible` to reach its
  version before it returns. It uses `VersionOracle::wait_visible_blocking`, a
  condition variable that `advance` notifies under the ring lock. The
  oracle's ring locks became poison-tolerant.
- **The version guard:** every way out of a commit after `oracle.begin`
  resolves the version.
  - **On an early `Err`:** a durable abort.
  - **On a panic:** the guard cannot write an abort, because the WAL's locks
    may be poisoned and a second panic while unwinding aborts the process.
    So it fences the handle at that version (`CodecError::WritesFenced`) and
    resolves the version in memory, so that waiters wake and report the fence
    instead of `Ok`. New commits are refused until the database is reopened.
  - **A failed abort record,** ignored until then, fences the same way.

  Two new tests drive both paths through a misbehaving `Dispatch`. Both fail
  with the guard disarmed.
- **The old window test, inverted:** the test that had demonstrated the
  visibility window (`a_returned_commit_can_be_invisible_while_an_earlier_one_is_pending`)
  now asserts the opposite, over the same race.
- **Docs:** ARCHITECTURE's read-your-writes section, the `wait_visible` and
  `snapshot_at` docs, and the Flight comments now say why the old "commit
  deliberately does not wait" stance was reversed.

**Why the harness missed it.** Every crash test built its image from a stopped
database, and none checked recovery against the `Ok`s handed out before the
crash. The guarantee lived in `wal/recover.rs`'s prose, and a test asserted
the opposite as intended.
- **New test:** `tests/crash_acknowledged.rs`. Eight committers run across
  four shards. At an unrelated instant the test reads the acknowledged set,
  then each shard's durable end, and keeps each log only through that end.
  Every acknowledged batch must survive, and every batch must be all or
  nothing.
  - **Without the wait,** it fails within the first few of its 24 rounds.
- **QUALITY_GATE:** now requires that test for commit-path changes, and asks
  that a guarantee stated in prose have a test that fails without it.

## 2026-12-01 -- The overload regression after 76f41b1: checkpoint stampedes, not the wait

**Two defects in 76f41b1.**
- **A hanging test.** `an_abandoned_version_is_aborted_rather_than_stalling_the_watermark`
  committed above a version it had left unresolved and expected the commit to
  return. Under the visibility wait it never does, so `gate.sh` hung there.
  The CI `release` run for 76f41b1 was cancelled, and nothing was published.
  - **The fix:** the test now asserts the new contract. The commit waits while
    the hole is open and returns once it is aborted.
  - **The rest of the suite:** all 2 145 workspace tests passed, with none
    hanging.
- **A collapse under overload.** The external ultrafastreservation benchmark
  (1 500 sessions/s/event, 4 shards, 4 CPUs) showed it: writes fell to a few
  hundred a second after about 15 s.
  - **Reproduced here**, with their harness on an image built from this tree:
    50 367 to 62 222 seats sold against 547a0b2's 72 980, and confirm p99 of
    13-20 s against 2.8 s.
  - **The embedded overload harness did not reproduce it,** neither at 1 500
    committers nor pinned to 4 CPUs.

**The cause, from gdb stacks taken mid-collapse.** The stacks were taken from
a helper container in yesnod's PID namespace with `SYS_PTRACE`, pointed at the
target's sysroot. Of 512 tokio blocking threads:
- **261** were queued in `checkpoint_staggered`, called from `enforce_policy`;
- **155** were waiting for shard locks the running checkpoint held;
- **60** were in `SyncRound`;
- **34** were in the visibility wait.

Server CPU fell from 420% to about 75%: idle, not busy.

`enforce_policy` ran `checkpoint()` whenever a checkpoint was due, and
checkpoints are serialized. So every committer that saw one due queued to run
a whole checkpoint of its own, back to back. That code predates 76f41b1. What
changed is the timing: the visibility wait and the rounds release committers
in bursts, so hundreds evaluated the policy at the same instant.

**The fix.**
- **A due checkpoint** is left to one already running or queued
  (`BackupBarrier::checkpoint_busy`).
- **A stall** still waits, so the memtable bound holds. But it waits for the
  running checkpoint, re-checks inside the slot (`checkpoint_staggered_if`),
  and checkpoints again only if room is still needed.

**Tests for the fix.**
- **A due checkpoint while one is held:** the writer must not wait. The old
  code made it wait.
- **Eight writers stalled behind a held checkpoint:** must start at most three
  checkpoints between them. The old code started eight. These are counted by
  `CheckpointStarted` events, because a checkpoint with nothing dirty does not
  advance the sequence `checkpoint_count_for_test` reads, and the first
  version of this test passed against the old code for exactly that reason.

**Results with their harness, same host.**

| Build | Seats sold | Confirm p99 | Browse p99 | `hold_best` errors |
|---|---|---|---|---|
| 547a0b2 | 72 980 | 2.8 s | 0.97 s | 411 |
| 76f41b1 | 50 367 / 51 423 / 62 222 | 13-20 s | 1.5-10.6 s | 6 434-11 422 |
| Fixed | 72 847 / 72 386 | 2.4-3.1 s | 0.78-0.99 s | 270 / 713 |

The decay from about 3 000 to 1 000 writes a second, and `hold_best`'s 30 s
p99, appear with 547a0b2 too, so they belong to the workload.

**A flake in the new crash test, fixed.** Round 15 slept 5 ms before its crash
image. Under a loaded gate no commit had returned by then, so there was nothing
acknowledged to check. It now waits for eight acknowledged commits first. It
still fails without the visibility wait, in round 3.

**Gates.** `gate-pg.sh` and `gate-mysql.sh` passed; `gate.sh` passed on the
rerun.

## 2026-12-01 -- External verification of 3bd9cda

The ultrafastreservation agent rebuilt its yesnod image at 3bd9cda and reran
the reservation benchmark: onsale-spike, direct mode, 4 shards, 4 CPUs, 20 s
of arrivals. Its own yesno conformance suite passes under `-race`, and every
run verified 0 oversold, phantom, lost or stuck seats.

**At 1 500 sessions/s/event,** two runs each:

| | 547a0b2 | 76f41b1 | 3bd9cda |
|---|---|---|---|
| Seats sold | 70.1k | 53.0k / 52.5k | 72.7k / 72.1k |
| Confirm p99 | 5.0 s | 19 s | 3.0 s |
| Hold-pick p99 | 3.4 s | 14 s | 2.0 s |
| Availability p99 | 1.7 s | 9.3 s | 1.0 s |
| Hold-best p50 | 9.3 s | 27 s | 7.2 s |
| Hold-best client timeouts | 1 885 | about 10.7k | 653 / 838 |
| Wall time | 88 s | 76 s | 61 s |

There were no retries in any run.

**At 300 sessions/s/event,** 76f41b1's gains are kept. p50 hold-best is
7.0 ms, hold-pick 4.5 ms and confirm 5.7 ms, against 547a0b2's 9.0, 5.3 and
7.4 ms. Hold-best p99 fell from 28 ms to 16 ms.

**Against the stock databases at overload,** yesno sells the most seats (73k,
against PostgreSQL's 61k and MySQL's 21k). It also has the best confirm p99
(3.0 s, against PostgreSQL's 24 s).

At moderate load, PostgreSQL is still about twice as fast on holds and
confirms. That is the only open finding, `no-conditional-write`: without a
conditional multi-key write, each hold and confirm costs two commit rounds.

So the overload regression (their item 7) is confirmed fixed. Their numbers
agree with this host's reproduction in the entry before last.

## 2026-12-01 -- Conditional batches and shard affinity

The ultrafastreservation benchmark asked for three things, and they were built
in one change. It found that yesno trails PostgreSQL on write latency at
moderate load because a hold and a confirm cost two commit rounds each, and
that a commit across three or four shards costs about 1.7x a single-shard one,
or 2x at 64 workers with half the throughput.

**Conditional operations.**
- **The builders:** `WriteBatch::insert_if_absent`, `remove_if_present` and
  `take_first_absent(key, lo, hi, n, also)`.
- **When they are judged:** a conditional batch locks its participant shards
  first, in the same ascending order as every commit. It judges each condition
  against the state before the batch, as the latest memtable version over the
  store, and resolves each take into inserts. Only then does it plan.
- **On failure:** any failed row releases the locks and returns
  `PreconditionFailed { rows }`, naming every failed row, before a version is
  assigned. Nothing is applied and nothing waits on it.
- **Takes:** a take skips ordinals that earlier rows of the batch insert under
  its key, and fails its row when fewer than `n` are free.
  - **Row order:** its inserts are interleaved at the take's row position by
    reference, so row order holds and `Op` is never cloned.
  - **Results:** `commit_outcome()` returns what each take chose.
- **Ordinary batches:** they keep planning outside the locks.

**Wire.**
- **Operations:** 5 is insert-if-absent and 6 is remove-if-present, both point
  rows. 7 is take-first-absent over the inclusive range `lo..=hi`.
- **Take columns:** a take needs a `count` column and reads an optional,
  nullable `also` column. Batches without takes keep the four-column schema.
- **Failure:** `FAILED_PRECONDITION`, with the rows as little-endian `u32`s in
  the `yesno-failed-rows-bin` trailer, and in the message.
- **Take results:** they follow the acknowledgement's sixteen bytes, as row
  (`u32`), count (`u32`) and ordinals. Batches without takes stay at sixteen
  bytes, so old clients are unaffected.
- **Capability:** the server advertises `FEATURE_CONDITIONAL_APPLY` (bit 3).
  Older servers already refuse unknown operation codes.

**Go client.**
- `InsertIfAbsent`, `RemoveIfPresent`, `TakeFirstAbsent` and
  `TakeFirstAbsentInto` build the rows; `Ack.Taken` maps a row to its
  ordinals; failures come back as `*PreconditionError{Rows}`.
- `decodeAck` now refuses a take of zero ordinals. That is why the old
  24-byte width test changed: 24 bytes is now a well-formed length.

**Shard affinity.** Routing is `map[vshard_of(key & route_mask)]`, through
`Manifest::shard_of_key` at every routing site.
- **Default:** the mask is all ones, which routes by the whole key, as before.
- **Setting it:** `DbOptions::route_mask`, or yesnod's `db.shard_key_mask` as a
  hex or decimal string. Like the shard count it is fixed at creation, and the
  daemon warns when the config disagrees with the manifest.
- **Format:** a masked manifest is written as v3, with the mask after the first
  CRC and under a second CRC. An older binary therefore refuses it on the
  version rather than misrouting keys. A default-mask manifest is still v2,
  byte for byte.
- **A test changed:** one manifest test used `FMT_MAJOR + 1` as its future
  format; it now uses the first major that no build has written.

**Tests.**
- **`tests/conditional_writes.rs`:**
  - **Failure:** applies nothing, and names every failed row across shards.
  - **Success:** one commit across shards.
  - **Takes:** the lowest free ordinals are chosen and mirrored, the batch's
    own inserts are skipped, too-few-free fails, and a take crosses chunk
    boundaries.
  - **Races:** of 8 threads claiming the same 50 seats, exactly one wins, and
    racing takes never hand out a seat twice (99 seats in 33 takes of 3).
  - **Reopen:** takes and route masks survive a reopen, and the routing holds
    when reopened with default options.
  - **Sabotage:** with conditions ignored, the condition and race tests fail;
    with the decoded mask dropped, the affinity test fails.
- **Manifest unit tests:** the v2 default bytes are unchanged, the v3 mask
  round-trips, and a damaged mask reads as a torn slot.
- **Config:** a parse test for `db.shard_key_mask`.
- **Go:** an integration test against the real yesnod, and an ack-decoding test.

The Go gate passed. The three repository gates ran after this entry.

**Addendum, the same day: a gate flake that predates this change.**
`readers_are_correct_while_a_checkpoint_syncs` failed two gate runs out of
three, with `the writer must have checkpointed repeatedly, got 5`. It ran its
writer for a fixed 1.5 s and then asserted `c > 5` checkpoints.
- **Not the change:** the same measurement on the pre-change engine and on the
  changed one gave 12-18 and 17-18 checkpoints with the whole binary running,
  and about 57 with the test alone.
- **The cause is load:** the gate's run of that binary takes about 50 s against
  22 s quietly, and that load drops the count to around 5.
- **The fix:** the test now runs until it has done the work it asserts (more
  than 10 checkpoints and 100 reader sweeps), with a 60 s deadline that only
  guards against a wedged writer. Both assertions are unchanged.
- **The same shape elsewhere:** a fixed-duration test with a non-vacuity floor
  measures the machine as much as the code. Prefer "until the work is done,
  with a deadline".

## 2026-12-01 -- External measurement of d1cecdb (conditional batches, route mask)

Reported by the ultrafastreservation agent; not reproduced here.
- **How it was run:** every hold, best-available pick, confirm, release and
  expiry is now one conditional Apply. The database was created with
  `db.shard_key_mask = 0x00ffffff00000000`, so each operation commits on one
  shard. Its conformance suite (`-race`) passes with and without the mask,
  and the MANIFEST reads as v3.
- **Per-operation p50, closed loop:** the host was at load ~23 from another
  project, and the variants were interleaved so all saw the same load.

  | variant | c=1 | c=16 | c=64 |
  | --- | --- | --- | --- |
  | conditional + mask | 2.1-2.2 ms | 2.5 ms | 3.5-4.1 ms ( p99 6-7 ms, 8.4k ops/s ) |
  | PostgreSQL stored functions | 1.9-2.2 ms | 2.2-2.5 ms | 2.9-3.4 ms ( p99 20-55 ms ) |
  | conditional, no mask | 4.0 ms | 3.0 ms | 5.0-5.5 ms |
  | saga ( 3bd9cda ) | 5.7-7.6 ms | 5.2 ms | 7-10 ms |

  **The mask is worth about 2x unloaded.** yesno's p99 is several times lower
  than PostgreSQL's at c=64.
- **Capacity:** onsale-spike, 5 events, 4 shards, every commit fsynced.
  - **yesno keeps up at every peak tested,** 300-1500 sessions/s/event: hold
    and confirm p99 stay under 100 ms with 0 errors. Hold p99 is 3.9-6.0 ms
    and confirm p99 3.8-7.1 ms.
  - **Before this change** (3bd9cda, saga), yesno kept up only to 300.
  - **PostgreSQL** keeps up to 600 and reaches a 15 s p99 at 1500.
- **Correctness:** every run was verified with 0 oversold, phantom, lost or
  stuck seats.
- **Open:** one c=64 `hold_pick1` run had a 33 ms p99 against 6-7 ms for the
  other probes, and it has not reproduced. If it recurs, look at checkpoint
  timing on that shard, since a take holds the shard lock while it scans for
  free ordinals.

## 2026-12-02 -- A fixed-size read stall at 64 clients, in every mode

The ultrafastreservation agent's quiet-host runs (load 1-2) of d1cecdb give:
- **Capacity:** yesno keeps up to 3000 sessions/s/event against PostgreSQL's
  600, with hold p99 4.2-6.6 ms from 300 to 3000.
- **At 4500:** yesnod is CPU-bound (p90 419% of a 4-CPU cap), and hold p99 is
  237 ms.
- **The latency tail:** they reported intermittent p99s of 13-31 ms at c=64
  on `hold_pick1`, `yn_read` and `yn_insert_one`.

**Their raw files show more than they reported** (`ultrafastreservation/
results/rtt/ab/yesno-{cond-aff,cond,saga}-{1,2}.txt`). At c=64:
- **`availability` (read-only):** p99 55-62 ms in **all six** runs,
  including the old saga mode, while p90 is 4-5 ms and max is only 1-3 ms
  above p99.
- **`yn_read`, a plain `FetchTicket`:** p99 27-30 ms in four of the six, with
  max within 1.5 ms of p99.
- **At c=1 and c=16:** neither probe shows it.

**Reading of it:**
- **One stall per probe:** with 2000 ops and 64 in flight, a single stall
  that every in-flight request waits out lands about 3% of ops at one
  duration, which is exactly a p99 that sits next to the max.
- **Fixed size:** about 30 ms for `yn_read`, and about twice that for
  `availability`.
- **Not new:** it predates d1cecdb, because the saga runs have it. It is not
  the conditional path, because the stalled probes only read.
- **Ruled out:** no timer of that size exists on yesnod's read path; the only
  nearby constant is the 25 ms reader-drain poll at shutdown.
- **Suspected:** a warm-up effect when concurrency first rises to 64.
  `yn_read` is the first c=64 probe and `hold_pick1` the first hold probe at
  that concurrency. Possible causes are HTTP/2 flow-control windows or BDP
  probing on the 8 client connections, Go- or Tokio-side pool growth, or
  delayed ACKs.

**Next step:** reproduce with their `cmd/rtt` against a local yesnod.
- **Client or server:** compare the server-side `DoGet` time with the
  client-side time.
- **Warm-up:** check whether it disappears if each c=64 probe is preceded by
  a short c=64 warm-up.

**Investigation, the same day.** I reproduced their probe sequence (their
`cmd/rtt`, `-c 16,64 -n 2000`) against a local release yesnod with their
config. yesnod ran in a user systemd scope, once with `CPUQuota=400%` (the
same `cpu.max 400000 100000` their compose `cpus: 4` gives, with no cpuset)
and once with a quota that never binds. A 10 ms sampler of the scope's
`cpu.stat` gave throttling per probe window. That is three runs each, with
their MySQL spike running on the host at the same time, so the absolute tails
are noisy.

**`hold_pick1` is the benchmark client, not yesno.** Its c=64 p99 was
15-21 ms in all six runs, with and without the quota, and it was never
throttled.
- **Why:** it is the first store probe after `Reset`, which empties the
  store's hold-id allocator. `nextSeq` then leases a block per event with
  `InsertOne` while holding `allocMu`, a single mutex for the whole store.
  The 5 events' leases therefore run as five sequential durable commits, and
  every worker's first hold queues behind them.
- **The arithmetic matches:** five commits of about 3 ms is about 15 ms with
  the mask, against the observed 14-19 ms. Five of about 4.5 ms is 21-25 ms
  without it, against the observed 24-31 ms. Later hold probes, with their
  blocks already leased, never show it.

**The fixed-size read stall did not reproduce here.**
- **`yn_read` at c=64:** never above a 5.7 ms max in six runs.
- **`availability` at c=64:** occasional 10-30 ms tails, but without the
  quota as well as with it.
- **The quota:** it did throttle, in small amounts (3-36 ms per run), during
  the probes that need more than 4 CPUs. Once that coincided with
  `availability`'s p99 rising from 6 to 15 ms.
- **Verdict:** CFS quota throttling is plausible for their numbers but
  unconfirmed. Their yesnod runs in docker at 31k reads/s against 46-50k
  here, possibly through docker-proxy, so the two environments differ.
- **Nothing in yesno:** no timer of that size exists on the read path.

**The decisive test is theirs to run.** Read the yesno container's
`cpu.stat` (`nr_throttled`, `throttled_usec`, under
`/sys/fs/cgroup/system.slice/docker-<id>.scope/`) before and after the c=64
probes. Alternatively, replace `cpus: 4` with a cpuset of four cores, for
example `cpuset: "5-8"`, which on this host are fast X925 cores. A quota
stall disappears under a cpuset. A note for that choice: CPUs 5-9 and 15-19
are the X925 cores and 0-4 and 10-14 the slower A725, so a cpuset must name
the same core type for every backend.

## 2026-12-02 -- Against tuned SQL, yesno's limit is CPU per Apply

The ultrafastreservation agent tuned PostgreSQL and MySQL to see how much of
the gap a DBA could close. Durability was unchanged (fsync every commit), on
the same 4 CPUs and 8 GiB on a quiet host. These are their figures, from a
single run per peak; I have not reproduced them.

**What the tuning was.**
- **Where the CPU went:** both SQL databases were CPU-bound, mostly on the
  per-section availability `COUNT` that 10% of sessions run. That was 74% of
  PostgreSQL's statement time at 900 sessions/s/event (31 ms a call) and 57%
  of MySQL's at 600 (306 ms a call). An index cannot fix it, because the cost
  grows with the number of free seats; yesno answers it with a bitmap
  cardinality.
- **The change that mattered:** a schema change to per-section free-seat
  counters, striped 16 ways and maintained in the same transaction.
- **What helped a little or not at all:** aggressive autovacuum helps
  PostgreSQL only without the counters, and MySQL stored procedures add a
  little. Pool size, `commit_delay`, `jit`, `wal_buffers` and MySQL's
  performance-schema, AHI and IO settings did nothing.

**Keep-up rate**, meaning the highest rate at which hold and confirm p99 stay
under 100 ms, in sessions/s/event:

| backend | stock | tuned |
| --- | --- | --- |
| yesno ( d1cecdb ) | 4000 | - |
| PostgreSQL | 600 | 3000 |
| MySQL | about 300 | 1500 |

**Hold p99, yesno against tuned PostgreSQL:**

| sessions/s/event | yesno | tuned PostgreSQL |
| --- | --- | --- |
| 2000 | 6.6 ms | 3.6 ms |
| 3000 | 6.7 ms | 52 ms |
| 3500 | 20 ms | 887 ms |
| 4000 | 60 ms | 2.1 s |
| 4500 | 239 ms | 3.9 s |

**Hot-seat at 1500:** tuned PostgreSQL sells as many seats as yesno (53.7k),
with a hold p99 of 14 ms against yesno's 4.5 ms.

**What it means for yesno.**
- **What the lead is now:** below about 2000 sessions/s/event, tuned
  PostgreSQL is as fast as yesno. What remains is availability without a
  denormalized counter, about 1.3x the keep-up rate on the same CPUs, and a
  much gentler tail when overloaded.
- **The limit is CPU:** yesnod sits at its 4-CPU cap from about 3500 up, so
  **CPU per Apply is the lever** for widening the gap. Durability is not,
  since each shard's group commit already amortizes the fsync.
- **Where their reports are:** `ultrafastreservation/results/sweep-tuned/`,
  `results/scen-tuned/hot-seat/`, and their README's "Tuning PostgreSQL and
  MySQL".

## 2026-12-02 -- Letting single-shard commits skip the sync round: refuted

The question was whether yesno could beat tuned PostgreSQL at 2000
sessions/s/event, where the benchmark measured a hold p99 of 6.6 ms for yesno
against 3.6 ms. Every hold is a single-shard commit under the route mask, so I
prototyped letting a single-shard commit sync only its own shard through its
group commit, as the one-shard path already does, instead of joining the
`SyncRound`. It is worse.

**Construction.**
- **The harness:** `.agents-workspace/tmp/affsync`, a standalone crate with a
  path dependency on `yesno-core`, timing `Db::insert` of one random key.
  Latency is to the return, which includes the visibility wait.
- **The loops:** a closed loop with N committers, and an open loop at a fixed
  total rate over 256 threads, timed from each commit's scheduled start, so a
  stall is not hidden by the commits queued behind it.
- **The runs:** 4 shards against the prototype and against 1 shard, three
  interleaved repetitions of 5 s each, on ext4 NVMe on a quiet host.
- **The prototype:** `if shards.len() == 1` became `if true` in
  `WriteBatch::commit`'s single-target branch. It was built into its own
  binary, and the source was restored straight afterwards.

**Results**, p50 / p99 in ms, as current rounds -> prototype -> 1 shard:

| load | current | prototype | 1 shard |
| --- | --- | --- | --- |
| closed, 16 committers | 3.0 / 5.0 | 3.9 / 6.2 | 2.6 / 4.4 |
| closed, 64 committers | 2.7 / 4.3 | 5.4 / 8.5 | 2.8 / 7-9.5 |
| open, 5 000/s | 1.9 / 3.0 | 4.8 / 6.6 | 1.8 / 2.7 |
| open, 10 000/s | 2.0 / 2.9 | 5.0 / 6.5 | 1.7 / 2.5 |
| open, 20 000/s | 2.0 / 2.9 | 5.2 / 6.7 | 1.7 / 2.5 |

The prototype also had one-off p99s of 49 and 87 ms.

**Why it is worse.** An acknowledgement waits for the visible watermark,
which passes a version only once every earlier version on every shard is
durable.
- **With rounds,** the shards' syncs are issued together, so those earlier
  versions resolve at about the same moment.
- **Without rounds,** each shard's syncs run on their own schedule, and a
  commit waits out its own sync plus the unaligned syncs of the others.
- **The rounds therefore make multiple shards cheap rather than costing
  them.** `wal/group.rs`'s `SyncRound` comment now says so, so the variant is
  not retried.

**What it says about the 2000-sessions gap.**
- **Not the commit path:** with rounds, 4 shards cost about 0.25 ms of p50 and
  0.3 ms of p99 over 1 shard. Fewer shards, option 1, can win back only
  that.
- **Not Flight at moderate load:** at 16 clients, the engine's commit latency
  (3.0 / 5.0 ms) roughly matches what the benchmark's `rtt` measured over
  Flight for a single insert (2.6 / 4.3 ms).
- **So the gap is above the engine:** about 3 ms of the 6.6 ms hold p99 lies
  in yesnod's request handling under bursty load, or in how the benchmark's
  API server and client drive it. The next step is a breakdown at that load
  rather than another engine change. Those are the `cpu-per-apply`
  measurements, plus a comparison of the benchmark's own server time for a
  yesno hold against yesnod's time for the same request.

## 2026-12-02 -- Where a write's CPU goes: thread sleeps, not bitmaps

This entry is the first pass at the `cpu-per-apply` TODO. The constraint is
that yesnod is at its 4-CPU cap from about 3500 sessions/s/event in the
benchmark's sweep.

**yesnod over Flight.**
- **Construction:** a release yesnod with line tables, pinned to four X925
  cores (5-8), driven by the benchmark's `cmd/rtt` at c=64 with 20 000 ops per
  probe, on cores 15-19. CPU came from `/proc/<pid>/stat` sampled every 10 ms
  and attributed per probe window. Context switches were summed from
  `/proc/<pid>/task/*/status`.
- **CPU per request:** 38-42 us for a read and 57-62 us for a single insert.
  A one-row Apply is 75 us and a four-row Apply 79-85 us. A store operation is
  190-250 us, which is two Applies, since the probe releases each hold
  untimed.
- **Kernel share:** about half of a write's CPU.
- **Context switches:** 2.3 voluntary switches per read and 7.7-8.2 per
  write.
- **User space**, from `perf` at 499 Hz, user only (`perf_event_paranoid` is
  2): about 23% glibc malloc/free, 10% memmove/memcpy, and 17% in out-of-line
  atomic helpers, which are mostly contended lock words and reference counts.
  No yesno symbol is above 1.1%.

**The engine alone.**
- **Construction:** `.agents-workspace/tmp/affsync`, one-key commits on 4
  shards, with a closed loop of 64 committers. CPU and switches came from
  `/usr/bin/time`.
- **CPU per commit:** about 62-66 us, of which 46-48 us is system time.
- **Sleeps:** 5.6 voluntary context switches per commit.
- **Syscalls,** counted under `strace -c`, which inflates them: about 15
  `futex` calls, 2 `pwrite64` (the batch's records and the commit marker are
  separate writes) and 0.17 `fdatasync` per commit. Each sync is accompanied
  by an `fcntl` and a `close` for its duplicated descriptor.
- **Where the condvar waits are:** a temporary counting build found per
  commit about 1.8 waits in the `SyncRound` (4 shards) or 1.9 in the
  `GroupCommit` (1 shard), plus 1.0-1.6 in `wait_visible_blocking`. So the
  visibility `notify_all` is not a herd; it wakes about once per commit.
  The remaining sleeps are contended mutexes: the shard write lock, which 16
  committers per shard queue on, the oracle's ring, and the round state.
- **Conclusion:** the engine's commit path, not Flight, is most of a write's
  CPU in yesnod. Most of that is the kernel putting committer threads to
  sleep and waking them about five times per commit.

**Refuted on the way.** Both measured by CPU per commit with three interleaved
repetitions, and neither kept.
- **Inline LSE atomics:** `-C target-cpu=native` made no difference, so the
  out-of-line atomic helpers cost nothing themselves; their samples are the
  contention.
- **Lock-free `Db::dirty_bytes`:** reading each shard's size from an atomic
  instead of under each memtable's read lock, on every commit, measured no
  difference (61-66 against 61-65 us). Reverted.

**What would actually cut CPU per write**, all structural:
- **Fewer handoffs per commit:** for example, the thread that completes a
  round finishes the commits it covers, instead of each waiting thread
  waking to finish its own.
- **Combining appends under the shard lock:** one thread applies and appends
  the queued batches, so 16 committers per shard do not sleep on the mutex
  in turn.
- **Lesser items:** one `pwrite` per commit instead of one per record, and
  fewer allocations and copies in Flight's decode and encode. These are
  worth a few microseconds each.

## 2026-12-02 -- Resolving durability in the sync leader: engine win, small server win

This was option 1 from *Where a write's CPU goes*: fewer handoffs per commit.
The prototype is saved as `.agents-workspace/tmp/affsync/handoff-resolution.patch`
(302 lines against b6025cd; `git apply` it to resume). It is not in the tree.

**What it changes.**
- **Before:** after appending, a committer slept for its sync round to close,
  woke, called `shard_durable` itself, and then often slept again in
  `wait_visible_blocking`.
- **Registration:** in the prototype, a committer registers
  `(target LSN, version)` with each participant's `GroupCommit` under its
  state lock.
- **Draining:** the fsync leader removes every registration its sync covered,
  in the critical section that publishes `synced`, and resolves them in one
  batch (`VersionOracle::shard_durable_many`) **before** waking anyone. Woken
  committers find their version already visible. `rotate_and_reclaim_if_quiet`
  drains likewise.
- **Exactly once:** whoever removes an entry resolves it. Registration
  refuses an already-covered target, so the committer resolves that one
  itself. A committer claims any registration still pending after its sync
  returns, which covers truncated targets and discarded leader results.
- **The error path:** it withdraws registrations first. If later syncs had
  already resolved every share, the commit is durable and returns `Ok`
  instead of writing an `Abort` under a version the oracle counts as durable.
- **Tests:** the WAL unit tests, `concurrency`, `durability`,
  `crash_acknowledged` and `conditional_writes` all passed on it. The full
  gate was not run.

**Engine** (`affsync`: one-key commits, interleaved, three repetitions;
counts from a temporary counting build).
- **Visibility waits per commit:** 1.64 -> 0.13 in a closed loop of 64, and
  1.09 -> 0.07 open at 20 000/s.
- **Voluntary context switches per commit:** about 5.3 -> 3.4.
- **CPU per commit, by configuration:**
  - 4 shards, open at 20 000/s: 44-46 -> 33-35 us.
  - 4 shards, closed at 64: 61-66 -> 53-57 us.
  - 4 shards, closed at 16: 104-121 -> 91-106 us, with throughput up about
    10%.
  - 1 shard, open at 20 000/s: 40-41 -> 27-28 us.
- **Latency:** equal or slightly better, except that 4 shards closed at 64
  were 0-6% slower in throughput and about 0.1 ms worse at p50, within noise
  on a second set of runs.
- **Mixed workload** (`shardsync`, half four-key batches, 32 committers):
  6-9% less CPU and 4% more commits on 8 shards, with the same latencies.

**yesnod** (the benchmark's `cmd/rtt` at c=64, four X925 cores, two
interleaved runs each).
- **CPU per request:** single insert unchanged at 50-52 us; one-row Apply
  63 -> 59-61 us; holds -2%; confirm 194-199 -> 185-186 us; release
  214-218 -> 206-207 us.
- **So 2-5% of a write's server CPU.** A request through yesnod also pays for
  Flight decode and encode, the tokio-to-blocking handoff, malloc and the
  network stack, and the change touches none of them.

**Verdict.** It is a real and clean engine improvement. At the server it is
worth about 2-5% of capacity under the CPU cap, which is small for moving
responsibility for durable resolution onto other threads. Not adopted
pending a decision. If it is adopted, it needs:
- unit tests for register, claim and drain, including the error path where
  every share was already resolved;
- `//!` updates in `wal/group.rs` and at `wait_visible_blocking`;
- the full gate, including the allocation tests, since the leader's drain
  allocates a `Vec` per sync.

## 2026-12-02 -- A different allocator saves more server CPU than the engine change

`perf` put glibc `malloc` and `free` at about 23% of yesnod's user-space
samples, so I measured replacing the global allocator.

**Construction.**
- **The builds:** `.agents-workspace/tmp/ynalloc` builds yesnod unchanged: it
  `include!`s `yesno-server/src/main.rs`, minus its inner doc line, and adds a
  `#[global_allocator]` chosen by a feature. The three variants are glibc,
  mimalloc 0.1.52 and tikv-jemallocator 0.6.1.
- **The load:** the benchmark's `cmd/rtt` at c=64 with 20 000 ops per probe,
  yesnod on four X925 cores, two interleaved runs per variant. The host was
  at load 6 from another project; the interleaving gave every variant the same
  conditions.

**CPU per request**, in us, as glibc -> mimalloc -> jemalloc:

| request | glibc | mimalloc | jemalloc |
| --- | --- | --- | --- |
| read | 36 | 34 | 34 |
| one-row Apply | 64-66 | 60 | 58-59 |
| four-row Apply | 77 | 71-75 | 70-71 |
| holds | 164-184 | 160-171 | 152-164 |
| confirm | 198-201 | 186-191 | 180 |
| release | 217-220 | 201-202 | 196-197 |
| availability | 101-107 | 79 | 77-78 |

- **jemalloc:** about 8-10% less CPU on writes, 25% on availability, 6% on
  reads.
- **mimalloc:** about two thirds of jemalloc's saving on writes, and the same
  on reads and availability.
- **p99:** unchanged, except availability, which improved from about 3.9 to
  3.1 ms.

**Comparison:** the saving is two to three times that of the
commit-handoff prototype, with no change to the engine.

**What adopting one costs.**
- **Scope:** a dependency of the shipped daemon. Bazel does not build
  `yesno-server`; the Docker images and cargo do.
- **Build policy:** `yesno-server/dist/Dockerfile` states that building the
  server needs nothing beyond `cc`, which is why TLS uses `ring` and not
  `aws-lc-rs`. mimalloc compiles through the `cc` crate alone. jemalloc runs an
  autoconf `configure` and `make`.
- **Page size:** jemalloc fixes the page size at build time, which breaks on
  AArch64 kernels with 16K or 64K pages. mimalloc detects the page size at run
  time.
- **Recommendation:** mimalloc. Decision pending.

**Decision, the same day: mimalloc, opt-in.** `yesno-server` has a
`mimalloc` feature, off by default, that sets `#[global_allocator]` in
`yesnod` only.
- **Why opt-in:** the default build and the published images keep glibc, so
  the Dockerfile's "only `cc`" policy holds whether or not it is enabled.
- **`Cargo.lock`:** it gains `mimalloc` 0.1.52 and `libmimalloc-sys` 0.1.49
  and nothing else. Adding the dependency had also moved `prost-build` and
  `prost-derive` from `itertools` 0.13.0 to 0.14.0, which their requirements
  allow but nothing asked for. Those two lines were reverted by hand, and
  `cargo build --locked` accepted the result.
- **Checks:** the Go integration suite passed against a `--features mimalloc`
  release yesnod, and the deployment guide describes the feature.
- **Not added:** jemalloc. It needs `configure` and `make`, and fixes the
  page size at build time; add it the same way if someone asks.

## 2026-12-02 -- The ultrafastreservation benchmark joins the repository

The benchmark is now at `yesno-flight-go/examples/ultrafastreservation/`. It
was imported at the user's request from the external project, which had no
history to carry over.

**Why there.** The repository keeps examples inside the component they
exercise, as with `yesno-core/examples/`, and this is a Go program built on
the Go client.
- **Nested module:** it stays its own module (`ultrafastreservation`, with
  `replace ... => ../..`), because it needs database drivers the client does
  not. Being nested, it is invisible to the client's `./...`.
- **No new gate:** the client's gate and CI job cover it. A top-level
  `examples/` would have needed a gate of its own, and `check-gate-parity.py`'s
  pattern matches a `gate.sh` only one directory deep, so that gate would never
  have been compared.

**Left out.** `bin/` (110 MB), `.claude/`, local SQLite files, and all of
`results/` except the `summary.md` and `report.html` of `latest`,
`sweep-tuned` and `four-d1cecdb`, plus `scen-d1cecdb`'s logs. Its
`.gitignore` admits exactly those. The README says which cited runs are
absent and that their figures are quoted as measured.

**Changed in the import.**
- **Paths:** the four `../yesno` references (the README link and image-build
  command, and both yesnod TOML comments) and `go.mod`'s `replace`.
- **Markers:** the repository's no-emoji rule. `cmd/report` printed check and
  cross marks into its HTML and Markdown, the README tables carried them, and
  so did the kept reports. All now say `passed` / `failed` / `yes` / `no`, and
  the diagram's arrowheads are `>` and `<`.

**Wiring.**
- **The gate:** `yesno-flight-go/gate.sh` runs `go mod tidy -diff`, `go vet`
  and `go test -race` in the example, and `bash -n` on its two run scripts.
  It then starts the debug yesnod it already builds on a free loopback port
  and runs the example's yesno conformance suite against it. `gofmt -l .`
  already reached the example, since gofmt walks directories.
- **CI:** the Go job's cache key includes the example's `go.sum`.
- **osv-scanner:** its recursive scan finds the example's `go.mod`, and its
  header comment now names it.
- **Bazel:** has no BUILD file there and ignores it.
- **`check-unwired.py`:** passes once the files are tracked. `bench.sh` is
  called by `sweep.sh`, and `sweep.sh` by the gate's syntax check.
- **Not checked:** `govulncheck` against the example's dependencies. Fetching
  and running it from the network was refused by the permission classifier,
  so the first osv-scanner run after the push is the check.

**A client race the new gate run exposed.** `TestBearerRolesAndLeadershipFence`
failed 1 run in 30 with `reader insert code = Unknown, EOF`.
- **Cause:** a server that rejects a DoPut early ends the stream while the
  client may still be sending. gRPC then returns `io.EOF` from Send and keeps
  the status for Recv. The client returned the EOF from `Write`, `Close` and
  `CloseSend` on all three DoPut paths, so the caller's error depended on the
  timing.
- **Fix:** `sendFailure` reads the status from `Recv` after a send-side EOF.
  The mutation path also passes it through `mutationFailure`, so a
  `FAILED_PRECONDITION` still becomes `*PreconditionError`.
- **Tests:** `dput_failure_test.go` covers the helper deterministically, and
  the integration test passed 90 runs in 90 with the fix.

## 2026-12-02 -- A Flight atomicity test made non-vacuous by construction

**The failure.** CI's `tests (workspace)` job failed on 3e47e6e (release run
46829524531), in
`yesno-flight/tests/client.rs::a_flight_query_never_observes_half_a_multi_shard_commit`.
- **Which check:** not the property. The non-vacuity check failed: the reader
  took 1 sample, after the last write, so nothing was observed during the 400
  two-shard commits.
- **Not the push:** nothing in that push touched it.

**My first fix was wrong.** It added a warm-up query before the writer
started, on the theory that connection setup delayed the first sample.
- **How it was disproved:** with the test database on tmpfs (`TMPDIR` under
  `/dev/shm`), standing in for CI's fast fsync, 10 interleaved runs each gave
  the original 10/10 passes and the warm-up version 6/10. The failing runs had
  1 sample at count 0.
- **What it showed:** 400 commits can finish inside a single Flight round
  trip, and the original passed on tmpfs only by where its first query fell.

**The fix.** Every 50 rounds the writer waits, with a 30 s deadline, until the
reader has completed one more query.
- **Why it works:** at least 8 samples then land strictly between commits by
  construction.
- **What it does not change:** the odd-count check on every sample. The writer
  pauses only between whole commits.
- **Measured:** 10/10 on tmpfs and 10/10 on disk.

**The same lesson as `readers_are_correct_while_a_checkpoint_syncs` on
2026-12-01.** A non-vacuity floor that depends on a race measures the machine.
Construct the overlap instead, and test the fix under the fast case, here
tmpfs, not only the slow one this host provides by default.

## 2026-12-02 -- A TODO sweep: four items

Of 55 open items, most were design or product decisions, needed hardware or
AWS access, or were waiting on another party. The consolidated list is in
`.agents-workspace/tmp/consolidated-todos.md`. The user chose four.

**`commit-path-wakeups-are-broadcast`: closed by measurement.** Today's
counting build found 1.0-1.6 visibility wake-ups and 1.8 round wake-ups per
commit. `notify_all` wakes waiters that mostly proceed, so there is no herd;
what costs CPU is the number of sleeps.

**`a-peers-invalid-expression-is-reported-as-an-engine-fault`: done.**
- **The variant:** `CodecError::BadExpression( &'static str )`, raised by
  `yesno-eval` for the seven errors that are statements about the expression.
  The two it keeps as `Invariant` are the engine's own.
- **The mappings:** Flight sends it as `invalid_argument` and the channel as
  `InvalidArgument`.
- **Flight test:** `roundtrip.rs::an_expression_with_no_value_is_the_callers_invalid_argument`
  pushes down `1 / 0` and `1 % 0`. It fails with `Internal` when the mapping
  arm is removed.
- **Channel test:** a unit test only, because the channel carries set
  expressions and none reaches the variant yet.

**`module-bazel-lock-is-stale-and-bazel-rewrites-it-silently`: done.**
- **The lock:** regenerated in the E2E image with
  `CARGO_BAZEL_REPIN=1 bazel mod deps --lockfile_mode=update`. The four
  missing workspace crates are now in it, and the diff was 1 998 JSON lines.
- **Error mode:** `.bazelrc` sets `common --lockfile_mode=error`. That is safe
  across hosts because every extension entry is `general`, none keyed by OS or
  architecture.
- **The gates:** CI runs no Bazel. `gate-pg.sh` and `gate-mysql.sh` both
  passed under `error` mode.
- **The re-pin command:** in `MODULE.bazel`, `AGENTS.md` and `.bazelrc` it now
  carries `--lockfile_mode=update`.

**`cpu-per-apply`, third pass: per-request logging was the largest cost.**
- **Construction:** a frame-pointer build (`RUSTFLAGS=-C force-frame-pointers=yes`,
  line tables, `--features mimalloc`, as released). It ran on four X925 cores
  under the benchmark's `cmd/rtt` at c=64 with 20 000 ops per probe, profiled
  by `perf record --call-graph fp -F 499` and bucketed by
  `.agents-workspace/tmp/prof/fpagg.py` and `drill.py`.
- **Where the user samples went:**
  - Flight service frames, 28%, mostly tracing;
  - the engine's commit path, 27%, of which 39% was `memmove` and 26%
    allocation;
  - gRPC and HTTP/2, 19%;
  - Flight decode, 10%;
  - engine reads, 10%;
  - the blocking pool, 5%.
- **The tracing share was 16% of all user samples:**
  - **Every request logged a line:** `yesno-server` formats with
    `FmtSpan::CLOSE`, and every per-request Flight span (`get_flight_info`,
    `do_get`, `do_get.read`, `do_put`, `do_action`) and six per-request
    completion events were at `info`.
  - **Routine failures logged at ERROR:** `#[instrument(err)]` logged every
    `Err` that way, including each routine conditional-write
    `FAILED_PRECONDITION`.
  - **Volume:** one run wrote 170 MB, 594 054 lines, about 13 000 of them
    ERROR.
- **The fix:**
  - **Levels:** those spans and events are `debug`, as the operator guide
    already said routine per-request detail should be.
  - **Failures, logged by fault:** `err(level = "debug")` on the four RPCs;
    every `Status::internal` in `yesno-flight` goes through `fault()`, which
    logs at ERROR; overload logs at WARN in `engine_status`.
  - **Result:** the same run now logs 11 lines and 3 KB.
- **CPU per request,** two interleaved runs each, before -> after: read 36 ->
  26 us, insert 52 -> 47, one-row Apply 61 -> 54, holds 167 -> 152, confirm
  178 -> 165, release 196 -> 183, availability 84 -> 64.
- **The next lever is a design change:** about 10% of user samples are the
  memtable copying a chunk's whole container into each commit's new version.

**Addendum, the same day: the logging change first broke the Bazel build.**
- **What happened:** `fault()` was inserted between `engine_status` and its
  `#[cfg(feature = "server")]`. The attribute then gated `fault`, and
  `engine_status` and its doc comment fell into the client-only build.
- **Why only Bazel saw it:** `gate.sh` passed, because no cargo invocation
  here builds `yesno-flight` without `server`. Bazel's
  `//yesno-flight:yesno_flight_client_pg` does, for the PostgreSQL cdylib, and
  `gate-pg.sh` and `gate-mysql.sh` both failed in the image's artifact build.
- **The fix:** `fault()` now sits above `engine_status`'s doc block with its
  own `cfg`. `cargo check -p yesno-flight --no-default-features` reproduces
  the Bazel configuration locally; run it after touching `cfg`-gated items in
  that crate.

## 2026-12-03 -- Where a small DoGet's 0.3 ms goes: the blocking-pool hop

Picked up `flight-per-call-overhead-is-about-0.3-ms`. Measured, not fixed:
the fix changes a recorded policy, so it waits for a decision.

- **Reproduced.** The ultrafastreservation `rtt` probe's `yn_read` (a
  `FetchTicket` of a two-element key) at c=1 against a local `yesnod`
  measured 0.28 ms p50, which matches the external 0.3 ms.
- **The construction:**
  - A scratch Go program, `.agents-workspace/tmp/percall/`, times four calls at c=1:
    - a Go-to-Go gRPC unary call as the floor;
    - Flight `ListActions` against `yesnod`;
    - a raw `DoGet` drained with `Recv`, with no Arrow decode;
    - the client's `FetchTicket`.
  - `cpu.sh` and `perthread.sh` read `yesnod`'s utime, stime and voluntary
    switches from `/proc`, per call and per thread.
  - `yesnod` runs with frame pointers and mimalloc on cores 5-8, the client
    on cores 15-19.
- **The split (p50):**
  - Go-to-Go gRPC: 31 us.
  - `ListActions`: 43-47 us, with about 1.3 voluntary switches per call.
  - Raw `DoGet`: 50-270 us, with about 4.0 switches per call.
  - `FetchTicket`: about 25 us above the raw `DoGet`.

  So the client and its Arrow decode are not the cost; the server's `DoGet`
  path is.
- **The DoGet latency is bimodal.** Its p50 moved between about 50 us and
  270 us from run to run, and its p90 was 200-450 us. This host's deepest
  idle state (LPI-3) takes 433 us to exit, and each thread handoff to an idle
  core can pay part of that. That is a likely reading of the slow mode, not a
  demonstrated one. An attempt to pin the cores awake with SCHED_IDLE
  spinners was confounded: wakeups across cgroups then waited for a slice,
  and `DoGet` rose to 2-3 ms.
- **The cost is the `spawn_blocking` hop.** All four tokio threads each took
  about one switch per call: the read bounces from the worker that received
  the request to the blocking pool, and back to whichever worker tokio wakes.
  Throwaway variants of `do_get`, compared with the committed code under
  alternating runs:

  ```text
  c=1, raw DoGet          p50     p90     server CPU/call   switches/call
    spawn_blocking (HEAD) 48-50   95-240  53-70 us          4.0-4.2
    one-batch handoff     57      183-202 51-56 us          4.1
    block_in_place        44-45   48-67   30-35 us          2.3-3.5
    inline on the worker  42-43   47-48   25-26 us          1.2-1.3

  rtt yn_read, 40 000 ops per level, two runs each
                          server CPU/op   c=16 ops/s     c=64 ops/s      c=64 p99
    spawn_blocking (HEAD) 27 us           56-66k         69-91k          3.5-4.1 ms
    block_in_place        35-46 us        58-59k         50-67k          9.2-14.4 ms
    inline on the worker  17-19 us        42-61k         75-109k         2.6-4.8 ms
  ```

- **What each variant was:**
  - **One-batch handoff:** a sink that holds the first batch and sends a
    one-batch answer whole through a oneshot, so the response task wakes
    once. It changed nothing; the switches are tokio's cross-thread
    scheduling, not the channel's close.
  - **`block_in_place`:** wins at c=1 and loses under load. It hands the
    worker's core to another thread on every call.
  - **Inline:** wins everywhere, with 35% less server CPU per read under load
    and c=1 latency at the `ListActions` floor. But it puts the read on a
    reactor thread, which the policy recorded in `do_get` and in LTM
    `database-apis-and-satellite-crates.md` forbids, because a major fault on
    the mmap would park the reactor.
- **Not done, and why.** Changing that policy is a design decision. A form
  that keeps most of the policy:
  - **The refactor:** turn the read closure into an iterator of batches.
  - **Inline part:** run the first batch on the worker; most answers end
    there.
  - **Blocking part:** hand a longer answer's iterator to `spawn_blocking`.

  Large scans, which touch most pages, then stay off the reactor, and
  small reads skip the hop. The same hop is in `get_flight_info` and in
  every write; a write's must stay, because a write waits on fsync.
- **Secondary finding:** a panic inside the `do_get` reader drops the
  channel's sender. The stream then ends as if the answer were complete, and
  the client sees fewer rows under an OK status. Not reproduced; found by
  reading.
- **Artifacts:** the one-batch sink prototype is
  `.agents-workspace/tmp/percall/lib.rs.sink`. The binaries are
  `.agents-workspace/tmp/prof/yesnod-fp-{after2,sink,bip,inline}`.

**Addendum, the same day: the hybrid, implemented.** The user chose it.
- **The shape.**
  - **The read is a state machine.** The `do_get` read closure is now
    `ReadBatches`, which produces one item per `step`. It has phases for
    opening the snapshot, lending a bitvector, staging masks, the container
    wire and the ordinal wire.
  - **The budget.** Each phase spends a chunk budget before the work it pays
    for, so running out leaves the state exactly where it was.
  - **Where it runs.** `do_get` takes one step on the worker. A bare-key read
    gets `INLINE_READ_CHUNKS` (16, at most about 128 KiB of store); an
    expression read gets 0, because lowering and `collect_set` are unbounded
    before the first chunk. If that step finishes the answer, the response is
    built without ever leaving the worker. Otherwise the same value moves to
    `spawn_blocking` and continues there under an unlimited budget.
  - **The chunk source is `Send`.** `windowed_source` returns a `Window` enum
    over `KeyStream` and `SetStream`, because `BoxedStream` is not `Send`.
    `Window` forwards every `ChunkStream` method, the defaulted ones
    included.
- **The panic finding is fixed on the pool side.** The blocking walk runs
  under `catch_unwind`, and a panic is sent as a fault instead of ending the
  stream as if complete. A panic on the worker fails the RPC, as before.
- **The test.** `a_read_cut_at_any_budget_answers_what_an_uncut_read_answers`
  is a unit test in `yesno-flight`.
  - **What it reads:** eight tickets, covering both wires and four bitvector
    windows (lent whole, lent then staged, staged only, refused), plus an
    expression over the ordinal wire and over the bitvector wire.
  - **What it checks:** each read is cut at every budget from 0 to 80 and
    must equal an uncut walk batch for batch, and the uncut ordinal answer
    must equal the inserted set.
  - **Checked against a planted bug:** a masks walk that takes its mask
    before checking the budget fails it, at budget 13.
- **Measured, alternating with the committed code and the throwaway inline
  variant:**

  ```text
  c=1, raw DoGet           p50       server CPU/call   switches/call
    HEAD (spawn_blocking)  265-330   171-214 us        4.4-4.5
    hybrid                 46-49     50-57 us          1.1
    inline (throwaway)     47-52     55-61 us          1.1

  rtt yn_read              server CPU/op   c=16 ops/s   c=64 ops/s   c=64 p50
    HEAD                   26 us           94-96k       142k         0.39 ms
    hybrid                 18.2 us         104-108k     182-192k     0.24-0.25 ms
    inline (throwaway)     18.4 us         110k         186-189k     0.25-0.26 ms
  ```

  The host was quieter than in the morning's runs, and HEAD's c=1 numbers
  were worse for it, which fits the idle-state reading of the slow mode.
- **Docs moved with it:**
  - `yesno-flight`'s module header (now *Page faults are bounded on the
    reactor*);
  - `tests/reactor.rs`'s header;
  - LTM `database-apis-and-satellite-crates.md`.
- **Left alone:** `GetFlightInfo` and every write still take the hop. A
  write must, because it waits on fsync.

## 2026-12-03 -- `tls.rs` hung in the gate, and now bounds every step

`gate.sh` on f4656b5 ended at the 1800 s per-binary limit (`exit status: 124`)
in `yesno-server/tests/tls.rs`, with
`mutual_tls_identifies_the_client_by_certificate_fingerprint` "running for
over 60 seconds". That test calls no `DoGet`: it connects with a client
certificate, runs a handshake, tries `get_flight_info` without a certificate,
and shuts down. So the read change in that commit is not on its path.
`gate-pg.sh` and `gate-mysql.sh` both passed on the same tree.

**It does not reproduce**: 10 runs through cargo, then the binary itself 300
times in sequence on an idle host and 200 times (all five tests,
`--test-threads=5`) with a busy loop on every CPU, each under a 20 s
`timeout`. All passed, each taking about 0.05 s. The cause is not known,
which is the `tls_reload.rs` situation of 2026-10-26 again: every network
step in the file was awaited with no bound, so a stall anywhere became a gate
that ended only at the binary limit and said nothing about which step.

**The fix is the same one**: `bounded( what, f )`, a 30 s
`tokio::time::timeout` that panics naming the step, around `start`, the
`connect` in `client()`, each `get_flight_info`, the handshake and its first
answer, and `shutdown` (whose own listener grace is 10 s here). No assertion
is loosened. Shown to be wired by setting the bound to 1 ms, which failed the
three server tests with `starting the server: no answer within 1ms`; restored,
20 runs out of 20 pass.

## 2026-12-03 -- What stands between yesnodb and Windows: a survey

Prompted by an amd64 Windows host (`vienne.local`, Windows 11 build 26200)
becoming available. No code was changed; this records what a port would have
to settle, so the survey need not be repeated.

**Type-checking for `x86_64-pc-windows-msvc`** from this aarch64 Linux host
(`rustup target add`, `cargo check --lib --bins --all-features`, Rust 1.100.1):

- `yesno-core` fails on exactly two errors, both `std::os::fd` in
  `db/readers.rs`'s hand-declared `flock`. With those two calls replaced by
  `File::try_lock` / `File::unlock` (stable since 1.89; `flock(LOCK_EX|LOCK_NB)`
  on Unix and `LockFileEx` on Windows, both per open handle, so the property
  the comment rests on, that two opens in one process conflict, survives) on a
  scratch copy, `yesno-core`, `yesno-arrow`, `yesno-wire`, `yesno-eval`,
  `yesno-flight`, `yesno-tantivy` and `yesno-opencl` all type-check clean.
- A type-check does not link, so it cannot see the hand-declared `extern "C"`
  `kill` behind `pid_is_live` in the same file, which does not exist on
  Windows. The pid half of the liveness disjunction needs a Windows answer, and
  "always live" is not one: it would make every slot unreclaimable.
- `yesno-channel` and `yesno-plugin` fail on 20 errors each, all Unix fd
  passing (`SCM_RIGHTS`, `msghdr`, `CMSG_*`, `poll`). The Windows analogue is
  sketched in `LTM/plugin-shape-performance.md` (`DuplicateHandle`, with a
  different handshake).
- `yesno-server`, `yesno-server-utils`, `yesno-operator`, `yesno-datafusion`
  and `yesno-e2e` stop at C build scripts (`ring`, `aws-lc-sys`, `zstd-sys`)
  that need a Windows C toolchain, so their own errors can only be counted on
  the Windows host.

**What compiles but means something else on Windows**, found by reading:

- **The page store's coherence premise.** `store/segment.rs`'s module comment
  says reads go through a `PROT_READ` `MAP_SHARED` mapping while writes go
  through `pwrite`, and that this "relies on `pwrite` and `MAP_SHARED` being
  coherent through a unified page cache -- true on Linux and macOS, not
  portable to Windows." Microsoft documents mapped views as not guaranteed
  coherent with `ReadFile`/`WriteFile`. This is the decision a port turns on:
  either the premise is measured to hold for local NTFS cached I/O and that is
  written down as the platform contract, or the Windows write path changes.
- **`wal/writer.rs`'s `sync_parent`** opens the directory with `File::open`,
  which fails on Windows without `FILE_FLAG_BACKUP_SEMANTICS`, so every WAL
  rollover would fail there.
- **Removing and renaming files that are open or mapped** (WAL generations,
  the rollover rename) depends on share modes and on whether `std` uses POSIX
  delete semantics. That needs testing on the host rather than reasoning.
- In `yesno-server`: the Unix control socket, `SIGHUP` certificate reload,
  `0o600` permission checks on secrets, and the LVM and EBS snapshot
  providers, which are Linux by nature.

**Addendum, the same day: measured on the Windows host.** The user chose
"measure first". The coherence premise in `store/segment.rs` holds on local
NTFS. A standalone `memmap2` crate found 0 stale reads in about 170 M checks
across one thread, 4 and 12 reader threads, and two processes, including
across `set_len` growth.

NTFS synchronously zero-fills up to a write past the valid data length:
87–178 ms for a 4 KiB write at 256–1000 MiB into a 1 GiB `set_len` file. A
sparse file removes that.

With a scratch patch (`try_lock`, a Windows `pid_is_live`, `seek_write`, a
backup-semantics directory sync, sparse shard files), `yesno-core`'s suite
passes 1 326 of 1 329 on Windows:

- one failure is `LOCK`: Windows locks are mandatory, so copying an open
  database's directory fails on it;
- two are timing bounds that a checkpoint three to four times slower crosses
  under parallel load. One of them has only 5% headroom on Linux too.

The numbers, constructions and open decisions are in
`LTM/windows-port-feasibility.md`.

**Second addendum: locks, flushes, Defender, and the server crates.**

- **The `LOCK` alternative works.** A `LockFileEx` lock on one byte at
  2^63 - 1 keeps per-handle exclusion and is released when its holder is
  killed, and it leaves the epoch readable and copyable. A refusal comes
  back as `Err` 33, which must be mapped to `WouldBlock`.
- **Flushing is not why checkpoints are slow; the first addendum guessed
  wrong.** Windows `sync_data` is faster than this Linux host's at p50
  (0.84 ms against 3.5 ms with one writer). Defender's `MsMpEng` used 16.4 s
  of CPU during a 17.9 s parallel run of the `concurrency` binary, so it is
  the leading suspect. Proving it needs an exclusion or a Dev Drive, which is
  the user's call.
- **The server crates on MSVC.** The C build scripts built without NASM or
  CMake. `yesno-flight` passes 77 of 77 tests on Windows. `yesno-server`
  shows 110 errors in 8 files once the fd-passing crates are compiled empty;
  most are the Unix-socket transport (52) and the plugin channel (35).

The details are in `LTM/windows-port-feasibility.md`.

**Third addendum: why Windows checkpoints are slow, after two wrong guesses.**

Defender was excluded from `C:\yw` for one set of runs, with the user's
agreement, and the exclusion was removed afterwards. Its CPU fell from 7–16 s
to 0.2–1.8 s per run, but checkpoints did not speed up, so the second guess
was wrong too.

The cause: on Windows, `FlushFileBuffers` on a file with a live mapping costs
in proportion to the file's total mapped bytes, and such flushes serialize
across the machine.

- With 16 flushers on mapped 1 GiB files, the machine manages 65 flushes per
  second in total (p50 248 ms). Unmapped, it manages 3 848.
- Mapping the same file as sixteen 64 MiB views costs the same as one 1 GiB
  view.
- The page store maps 1 GiB segments and flushes three times per shard
  checkpoint. With the scratch `SEGMENT_SIZE` at 64 MiB, the whole parallel
  lib run and the `concurrency` binary pass on Windows, because the tests'
  databases stay small. A grown shard would not be helped.
- `FILE_FLAG_WRITE_THROUGH` writes avoid the flush (p50 54 us) and stay
  coherent with the map, but their durability needs a power-loss test.

The durability path is the port's real design question. Tables are in
`LTM/windows-port-feasibility.md`.

**Fourth addendum: the same measurement on Linux on the same machine.**
WSL2 (Ubuntu 24.04, x86_64, ext4 on the same NVMe drive) flushes a mapped
1 GiB file exactly as fast as an unmapped one: 2 790/s against 2 800/s with
16 threads, where native Windows manages 65/s. The coherence checks pass there
too. So the mapped-flush cost is Windows' own, not the hardware's. The
details are in `LTM/windows-port-feasibility.md`.

**Fifth addendum: the mapped flush can be avoided.**

- The cost is the data flush walking the mapped section, not the device cache
  flush: `NtFlushBuffersFileEx` with data-only or no-sync flags is just as
  slow.
- `FlushViewOfFile` on only the written range of the read-only view writes the
  pages `WriteFile` dirtied, at one 4 KiB device write per call by the disk
  counters. Followed by a device flush through a small unmapped file, it gives
  7 207/s at 16 threads against today's 65/s.
- `FILE_FLAG_WRITE_THROUGH` writes need no flush at all (68 204/s), but
  whether they are durable on this drive needs a power-loss test.
- Neither route covers NTFS metadata, so a Windows design would bring the
  valid data length to the end at growth and give up holes.

The details are in `LTM/windows-port-feasibility.md`.

## 2026-12-03 -- The Windows page store flushes written ranges, not the file

The user chose the range flush. Implemented in `store/segment.rs`, with what
`yesno-core` needed to build and run on Windows at all. Before this,
`write_at` returned `Unsupported` there and `db/readers.rs` did not compile.

**What changed**

- **`SegmentedMmap::sync` on Windows.** When no metadata changed, it calls
  `FlushViewOfFile` over exactly the ranges written since the last sync,
  then flushes the drive's cache through a never-mapped companion file,
  `<shard>.flush`. The companion file's byte is rewritten first, so the
  flush is certainly sent.
- **The full `FlushFileBuffers`** runs when metadata did change: growth, or
  a write past `durable_vdl`. `durable_vdl` is a valid data length *queried*
  (`FSCTL_QUERY_FILE_REGIONS`) before a full flush that then completed.
  Such a write also pads the valid data length out to the next 8 MiB
  boundary, with one 4 KiB page of zeroes, so later checkpoints take the
  range path. The floor for padding is the queried length at open, raised
  by every write.
- **Shard files on Windows are not sparse.** Linux behaviour is unchanged:
  every new arm is `cfg(windows)`.
- **`db/readers.rs`** uses `std`'s `File::try_lock`/`unlock` (still `flock`
  on Unix) instead of the hand-declared `flock`, and has a Windows
  `pid_is_live` (`OpenProcess`, `GetExitCodeProcess`).
- **`wal/writer.rs`** has a Windows positional write, and a `sync_parent` that
  opens the directory with `FILE_FLAG_BACKUP_SEMANTICS` and write access.
- **Two tests:** the `st_blocks` test is gated to Unix, and the two
  `durability.rs` corruption tests use seek plus write.

**Two findings that shaped it**, both measured on vienne before coding:

- `FSCTL_QUERY_FILE_REGIONS` reports the valid data length exactly, and it
  survives a flush and a reopen.
- **A single zero byte written past the valid data length does not move
  it**, while a single `0x01` byte or a 4 KiB page of zeroes does. So the
  code never assumes a write moved the length. It only trusts a queried
  value, and pads with a whole page.

**Results**

- On Windows, `cargo test -p yesno-core --all-features` passes **1 331 of
  1 332**. The one failure is `crash_acknowledged`, the mandatory lock on
  `LOCK`, which is out of scope here.
- The two checkpoint-timing tests that failed under full parallel load with
  1 GiB segments now pass. `concurrency` manages 69–72 checkpoints with a
  244 KB peak, against 20–27 and 270–280 KB before; Linux gives 96–107 and
  244 KB.
- On Linux the suite passes 1 331 of 1 331, and clippy and fmt are clean.

**Tests, and a calibration that found a hole in them.** Three new
`cfg(windows)` tests in `store/segment.rs`:

- the range path is taken exactly when no metadata changed (flush counters);
- a reopen pads only above what is on disk;
- a property test that padding never changes what the file holds, through
  syncs and reopens, with zero-valued writes included.

The first sabotage, forcing the padding floor at open to 0, **passed every
test**. Uniform random writes almost never put live bytes in the one page
padding targets. The reopen test now writes live bytes exactly there before
reopening. The property test biases half its writes to end just below an
8 MiB boundary. With the same sabotage, both now fail: "padding landed on
bytes written before the reopen", and a first difference at byte 8 388 607.

**`unsafe`.** The policy asks for a SAFETY comment, a JOURNAL note, and a
property test that fails if the invariant breaks.

- `db/readers.rs` lost two blocks (`flock`) and gained one (`pid_is_live`);
  `store/segment.rs` gained two (`FlushViewOfFile`, `DeviceIoControl`). The
  `miri-cannot-reach-the-mmap-unsafe-sites` count is now 94 blocks.
- `FlushViewOfFile` takes a `&[u8]` borrowed from a held `Arc<MmapSegment>`,
  so its range is mapped by construction.
- The `DeviceIoControl` buffers are locals sized by their own types.
- The invariant the new code actually relies on, that padding lands only
  above every byte ever written, is the property above, calibrated by
  sabotage.

**Not verified: durability under power loss.** Every primitive is a
documented flush, but nothing here cut power. Also untested: ReFS and Dev
Drive, where valid data length behaviour may differ.

## 2026-12-04 -- On Windows, lock one byte past the end of LOCK

The Windows `yesno-core` suite had one failure left. `crash_acknowledged`
copies the data directory while the database is open, and the copy failed
on `LOCK` with `ERROR_LOCK_VIOLATION`. Windows locks are mandatory, and
`std`'s `File::try_lock` locks the whole file, so no other process could even
read the 8-byte epoch. Any plain copy of an open data directory, such as a
cold backup tool, would fail the same way.

**The change.** `acquire_lock` now goes through `try_lock_database`, which is
`File::try_lock` on Unix and unchanged there. On Windows it is `LockFileEx` on
one byte at offset 2^63 - 1. The properties were measured on vienne before
choosing it (see the second Windows addendum of 2026-12-03):

- per-handle exclusion within one process;
- another process's lock is seen;
- the lock is released on unlock, on handle drop, and when the holder is
  killed;
- the file stays readable and copyable while it is held.

A refusal is `Err` 33, which the code maps to `WouldBlock`, as `std` does for
its own `try_lock`. Without that, a held database would report
`LockUnavailable` instead of `AlreadyOpen`. A whole-file lock overlaps the
byte, so the existing tests that probe `LOCK` with `std`'s `try_lock` keep
working.

**Tests.** The new `cfg(windows)` test,
`windows_an_open_databases_lock_file_stays_readable`, checks four things:
`LOCK` reads as 8 bytes with an epoch of at least 1 while the database is
open, it copies, a second open is refused as `AlreadyOpen`, and the database
reopens once closed. **Calibrated by sabotage** on vienne: with the Windows
arm put back to `file.try_lock()`, it fails with "LOCK must be readable while
held: `Err` 33"; restored, it passes.

**Results.**

- On Windows, `cargo test -p yesno-core --all-features` passes **1 333 of
  1 333**, `crash_acknowledged` included.
- `unsafe`: one new block, `db/mod.rs`'s first, so 95 blocks across ten
  files. Its SAFETY comment covers the handle, the `OVERLAPPED` local, and why
  the call is synchronous.

## 2026-12-04 -- The operating-system calls move to yesno-platform, and the move was unsound at first

The maintainer asked for the Windows compatibility part to live in one crate,
and for `yesno-core` to keep no `unsafe` it does not really need. The new
`yesno-platform` crate now holds every call `yesno-core` made besides mapping
a file: the page store's file (`StoreFile`, with the Windows range flush), the
database lock, process liveness, the positional write and the directory sync.
The Unix calls moved too (`kill`, `fallocate`), since they are the same layer.
`yesno-core` has no `cfg(windows)` or `cfg(unix)` left outside tests, and its
remaining `unsafe` is file mappings (two in `store/segment.rs`, two in
`db/readers.rs`), SIMD intrinsics and JIT calls. Those are the design rather
than a platform shim, so they stay.

- The `errno` accessor needed no replacement: `std::io::Error::last_os_error`
  reads it, so its hand declaration and the macOS link failure it once caused
  are gone.
- `db/readers.rs`'s three test-only writable mappings became positional writes
  of a copy (`Forged`). Their comment had argued soundness from "nothing else
  maps the file", which was false while a test held a registration.
- The orphaned doc paragraph about `kill( pid, 0 )` in `db/readers.rs`, which
  had been attached to `LOCKS_DIR`, is now part of `pid_is_live`'s comment.
- `sync_parent` on Unix used `path.parent().unwrap_or(".")`, which gives an
  empty path for a bare file name, and `File::open("")` fails. The shared
  `fs::sync_parent_dir` maps an empty parent to `.`, as the Windows arm
  already did.

**The first version of the crate's API was unsound, and the maintainer saw
it before I did.** Four problems, all fixed before anything was committed:

1. `MappedViews::view_at` returned `&[u8]` over a whole 1 GiB segment, and the
   range flush held it across `FlushViewOfFile` while other threads `pwrite`
   into the same segment. That is a shared reference to bytes being mutated.
   A view is now raw (`View { offset, ptr, len }`); the flush needs addresses,
   not a slice.
2. `flush_view` was a safe function taking any slice, justified by the claim
   that Windows rejects an address that is not a view. That was never measured.
   It is now an `unsafe fn` whose caller must name a live view, and
   `MappedViews` is an `unsafe trait` whose contract is that every view is a
   live mapping **of this file**. The second half is about durability, not
   memory: a view of another file would make `sync` report success for writes
   it never flushed.
3. `StoreFile::file()` handed out `&File`, and safe code can shrink a file
   through one (`set_len`) under live mappings, or write past the Windows
   bookkeeping. It is gone. The store maps the file through `AsRawFd` /
   `AsRawHandle`, which safe code cannot write through. Not `AsFd`, because a
   `BorrowedFd` can be cloned into an owned `File` in safe code.
4. `grow` compared the length and then called `set_len` without a lock. Two
   concurrent growths could apply their lengths in reverse order and shrink
   the file. A mutex now serializes them. `concurrent_growth_never_shrinks` has
   8 threads × 2000 growths; with the lock removed it failed 5 runs of 5.

Where the obligation now sits: mapping the file is the caller's `unsafe`, and
`StoreFile::write_all_at` is one of the things that can change mapped bytes.
So the store's `SAFETY` comment at its `map` call now names its own writes and
the invariant (I2) that keeps them off published bytes, alongside I6 and the
local-filesystem rule. That obligation was always there; it had been argued
only for other processes.

- New `unsafe`: `unsafe impl MappedViews for Published` in `store/segment.rs`.
  `published_views_are_exactly_the_segments_that_contain_each_offset` checks
  base, address and length for each offset, across two segments. It fails
  when the impl reports base 0. Counts: 93 blocks across thirteen files and
  38 `unsafe fn`, over both crates; `check-unsafe-count.py` now counts
  `yesno-platform/src` as well.
- The three Windows durability tests moved with the code. They now run over a
  whole-file mapping, not segments.
- `scripts/check-lean-core.sh` no longer counts `yesno-platform` toward the
  core's budget of 5 direct and 36 total. The exemption holds only while the
  crate itself has no normal dependencies, and the script checks that. When a
  dependency was added to the crate as a test, the script failed on both the
  new check and the total.
- Bazel: `//yesno-platform:yesno_platform`, a dependency of `//yesno-core`,
  and a repinned `MODULE.bazel.lock`. The repin wrote `CARGO_BAZEL_REPIN: "1"`
  into the lock's environment record. A second `--lockfile_mode=update`
  without the variable normalized it to `null`, and `--lockfile_mode=error`
  then accepted the lock.
- Windows (`vienne.local`): `yesno-platform` and `yesno-core` pass 1 317 of
  1 317. That is the core's 1 305 plus the platform crate's 12.

## 2026-12-04 -- A Windows CI job, and a Windows lint the local gate can run

`windows-port-remaining` listed "a Windows CI job" as open, with nothing running
the Windows code outside `vienne.local`. Two changes close the part of that
which needs no decision:

- `ci.yml` has a `windows` job on `windows-latest`. It runs clippy
  ( `-p yesno-platform -p yesno-core --target x86_64-pc-windows-msvc
  --all-targets --all-features -- -D warnings` ), then `cargo test` of the same
  two crates. The server crates are left out because they do not build for
  Windows yet; the `-p` list widens as they are ported.
- `gate.sh` runs the same clippy line from Linux. Clippy stops at metadata and
  never links, so it needs only the target's standard library, not MSVC or a
  Windows host. A host without the target reports the skip by name in the
  verdict, as a missing client toolchain already did; `client_skips` became
  `host_skips` for that. `EXPECT_STEPS` went 24 -> 25 and 30 -> 31.

**The first run of the cross-check found a real lint.**
`i6_punching_returns_allocated_blocks_to_the_filesystem` ended its
`cfg(not(target_os = "linux"))` arm with a `return;`, which is redundant
there because the Linux arm is compiled out. Clippy rejects it, and no Linux
build ever compiles that arm, so it had sat there since the test was written.
Fixed by dropping the `return`; behaviour is unchanged on every target.

Verified: the cross-check failed on that line before the fix and passes
after. On `vienne.local`, both of the job's commands pass as written: clippy is
clean, and the tests pass 1 318 of 1 318 across 25 binaries ( the earlier entry's 1 317
predates the `Published` views test ). The routine gate passes, with all 25 steps run.
`check-gate-parity.py` agrees. Note that its clippy comparison unions the flags
of every clippy line in a file, so a flag dropped from only the Windows line,
while the workspace line still carries it, would not be reported.

**Not verified: the workflow itself.** As with every job in `ci.yml` before
its first run, the runner image, cache paths on Windows, and `shell: bash` are
untested until GitHub runs it.

## 2026-12-04 -- The Windows CI job's first run: every Windows shard cost 1 GiB of disk

The `windows` job ran for the first time on the push of `a7d9771`. Clippy
passed; three `db::tests` failed inside `Db::open` with
`Invariant("shard file I/O error")`. None reproduced on `vienne.local` in six
runs of the lib suite, at 16 threads and at the runner's 4.

**The cause was disk, and it is a product defect, not a CI one.** The store
grows a shard file in whole `SEGMENT_SIZE` ( 1 GiB ) steps, and on Windows the
file is deliberately not sparse, so NTFS allocates every byte. A fresh
database therefore cost 1 GiB of disk per shard. Sampling C:'s free space on
vienne put the lib suite's peak at 43.2 GB; sampling the temp directory showed
every shard file at exactly 1.00 GB. Vienne has hundreds of GB free, and the
runner does not. The store's `io_err` maps every `io::Error` kind but
`NotFound` and `PermissionDenied` to one string, which is why the message
named no cause.

**Fix, chosen by the maintainer from three options:** grow in 8 MiB steps on
Windows. Implemented as `SEGMENT_SIZE = if cfg!(windows) { 8 MiB } else
{ 1 GiB }` rather than by replacing a short last segment as it grows, which
was the option as offered: the replacement would recreate a segment, against
I6's wording, while a smaller segment keeps every mapping append-only and
changes nothing else. The header's floor of 256 MiB stays for sparse
platforms; its reasons are address space and `Arc` traffic, and neither is
what a Windows segment costs.

One consequence needed code: a shard written on Windows, copied to Linux,
ends partway through a 1 GiB segment. Its last segment would be mapped short,
growth never remaps it, and a cell written past the old end could not be read
back. A writable open now rounds the file up to a whole segment first.
`a_writable_open_extends_a_short_file_to_a_whole_segment` covers it; with the
rounding disabled it fails at the length check, and with that check also
removed, the read-back fails with "extent straddles a segment boundary".

The suspected cost, a full flush per 8 MiB of growth on top of the
valid-data-length crossings, did not show: one growing shard checkpointed 64
times took 3 308 and 3 361 ms in total at 8 MiB against 3 410 and 3 427 ms at
1 GiB, ending at 512 MiB against 1 024 MiB. Many concurrent shards and large
shards were not measured. Figures and construction are in
`LTM/windows-port-feasibility.md`, "Disk cost per shard".

Verified on vienne: Windows clippy clean, `yesno-core` and `yesno-platform`
1 319 of 1 319 across 25 binaries, with the whole suite's peak disk at
1.52 GB.

## 2026-12-04 -- The Windows CI job went green, then widened from two crates to nine

The second run of the `windows` job, in release run 47302164683 on
`62ec86d`, passed: clippy clean, 1 319 of 1 319 tests across 25 binaries. The
whole release run passed with it, so the 8 MiB segment fix did what the
previous entry said it would.

The job then covered two crates out of fifteen, and the TODO said to widen
`-p` "as the server crates are ported". That wording assumed that only
`yesno-core` and `yesno-platform` built for Windows. A cross-check of every
workspace crate from Linux ( `cargo clippy -p <crate> --target
x86_64-pc-windows-msvc --all-targets --all-features -- -D warnings` ) sorted
them:

- clean: `yesno-arrow`, `yesno-wire`, `yesno-eval`, `yesno-opencl`,
  `yesno-flight`, `yesno-tantivy`, besides the two already covered;
- not checkable from Linux: `yesno-datafusion`, whose `zstd-sys` build script
  compiles C for the target with no MSVC here;
- real Unix-only code: `yesno-channel`, `yesno-plugin`, `yesno-server-utils`
  ( `std::os::unix` ), and `yesno-server`, `yesno-operator` and `yesno-e2e`
  on top of them.

On `vienne.local`, at an archive of `62ec86d`, the exact commands the widened
job runs passed for all nine crates: clippy clean, and 1 605 of 1 605 tests
across 61 binaries, from a cold target directory in 89 s plus 343 s.

So the job and the gate's cross-check now list them. Two asymmetries are
deliberate and commented on both sides:

- `yesno-datafusion` is in CI's lines and not in `gate.sh`'s, for the build
  script above. `check-gate-parity.py` compares flags, not `-p` values, so it
  neither catches nor objects to this; the comments are the record.
- The job's timeout went from 45 to 60 minutes. The two-crate job took 13
  minutes on the 4-vCPU runner, and the widened build is several times
  larger; a timeout would block a release the same way a failure does.

Verified: `check-gate-parity.py` passes, the eight-crate cross-check passes
from Linux, `bash -n scripts/gate.sh` passes. The widened job has not run on
GitHub yet.

## 2026-12-04 -- `the_log_stays_bounded_when_checkpoints_are_rare` failed once on CI, cause not found

Release run 47348114214 ( `76739a8`, a CI-only commit ) passed the widened
`windows` job and failed `tests (workspace)` on Linux, in
`yesno-core/tests/concurrency.rs`:

```text
  205 commits, 8 rare checkpoints, peak log 19200 bytes
  log peaked at 19200 bytes for 205 commits, which is most of the whole history
```

It is the first failure of this test in the CI history that `gh` still lists.
No Rust code changed in that commit.

**The numbers.** One single-value insert costs 120 log bytes, measured with
a scratch probe ( `.agents-workspace/tmp/walsize-probe/` ), not the ~72 the test's
comment assumes. So 205 commits are ~24 600 bytes of history, the peak held
**78%** of it, and the assertion ( `written * 40` ) allows 33%. Three local
runs here: 473-493 commits, peaks 8 040-8 640 bytes, about 14%.

**Not explained yet, and the first explanation was wrong.** The first reading
was that `GroupCommit::rotate_and_reclaim_if_quiet` skips the cut whenever a
writer appended during the checkpoint, and that on a slow host no checkpoint is
ever quiet. That cannot be it. A commit appends under the shard's `write`
lock, and `Db::checkpoint` holds that same lock from the memtable snapshot
through the rotate, so the "quiet" comparison should always hold and every
checkpoint seals its shard's active generation. What a checkpoint keeps is the
newest sealed generation when a commit was appended but not yet visible at the
snapshot ( `wal_replay_lsn` below its end ), plus whatever arrived since: about
one interval, which is the ~15% measured here.

**Not reproduced.** The test alone, the whole `concurrency` binary, pinned to
one or two CPUs, and with 2-10 ms injected into every `fsync` and `fdatasync`
( `strace -e inject=...:delay_exit=` ): 17 runs, peaks 6 000-8 640 bytes over
321-524 commits, never above ~16% of history. The CI run is unlike all of
them in one respect, a commit count of 205 against 321 or more, so that host
was slower in some way these simulations do not capture.

So the test's bound is not to be loosened: it pins the property that failed,
and how the log came to hold 78% of the history on that runner is open.

## 2026-12-05 -- `wal-peak-on-a-slow-ci-runner`: how the log is cut, and two more causes ruled out

A scratch copy of the failing test ( `.agents-workspace/tmp/walpeak/` ) records
each checkpoint's `WalGenerationRotated` events through `DbOptions::events`,
plus the log size and the visible watermark after it. No `src/` change.

**How the log is normally cut.** Every checkpoint rotates both shards, and
each rotation reclaims the generation sealed by the *previous* checkpoint,
never its own: the generation it just sealed ends at the physical end of the
log, and some commit is almost always appended there and still waiting for its
group fsync, so `wal_replay_lsn` is below that end. So the log after a
checkpoint holds one interval plus what arrived during the checkpoint, ~14%
of an 8-checkpoint run here. That matches the earlier local measurements.

**Ruled out, besides the two in the 2026-12-04 entry:**

- Uniform CPU starvation. One CPU shared with 4 and 12 busy loops brought the
  commit count down to 160-308, the CI run's range, and the peak stayed at
  16-19% of history.
- Periodic long fsyncs. 200 and 400 ms injected into every 150th
  `fsync`/`fdatasync` ( `strace -e inject=...:when=400+150:delay_exit=` ):
  15-18%. In hindsight this cannot do it: during a shared fsync stall every
  writer is blocked too, so the log stops growing as well.

**What would produce 78%.** The log has to keep growing while the
checkpoints reclaim nothing, which means `w` stalls while appends continue.
`w` is a prefix rule, so one commit stalled between its append and becoming
visible holds it back while the other writers keep committing behind it, and
each checkpoint that runs then finds `wal_replay_lsn` where it was. A
preempted or page-faulting thread at exactly that point would do it. That is
a hypothesis: none of the tools here can stall one thread, and adding a hook
to `src/` to do it is the research code the repo rules keep out. If it holds,
the test's bound is a statement about scheduling as much as about
reclamation, and the honest fixes are on the engine side ( reclaim through
the durable LSN rather than the visible one, if that is sound ), not a looser
bound.

## 2026-12-05 -- Two more timing failures on a docs-only commit, one of them a missing precondition

Release run 47371108943 ( `f1e8b80`, docs only ) failed two jobs, each in a
different test, neither of them the log-peak one above.

**Windows: `commit_times_never_invert_under_contention` found "only 0
commits".** The test reads every commit stamp back out of the `.wal` files
after closing the database, so it silently assumes that no checkpoint cut the
log while it ran. It opened with the default policy, whose 60 s interval is
checked on the commit path against the time of open, and a checkpoint on a
database that has gone quiet cuts the log to nothing. On the Windows runner
the `concurrency` binary ran for over five minutes ( 16:09:21 to 16:14:38 in
the job log ), long enough for this test to cross the interval. Calibrated:
with `interval_secs: 0` the test fails here with exactly that message, "only 0
commits were observed"; with the fix it passes. The fix gives the test the
never-firing policy `the_log_stays_bounded_when_checkpoints_are_rare` already
uses. The assertions are unchanged; the precondition they rest on is now
stated. Only `yesno-core/tests/` changed, which Bazel does not compile
( `yesno-core/BUILD.bazel` globs `src/**` ), so `gate-pg.sh` and
`gate-mysql.sh` would build identical artifacts and were not run.

**Linux: `a_gap_is_taken_between_shards_and_not_by_the_default_path`**, plain
checkpoint 200 ms against staggered 308 ms, where the test needs the plain one
two 60 ms gaps faster. Its third recorded failure: 2026-11-06 in a local gate
( 1.77 s against 1.43 s ), 2026-12-02 on CI ( release run 46927867326 ), and
this one. Each time it is fsync jitter between two single-shot checkpoint
timings. Earlier sessions deliberately kept the bound, so it is left
unchanged here and put to the maintainer. A candidate that keeps its power:
compare the staggered call against the **minimum** of several plain
checkpoints. A default path that slept would make every plain sample at least
two gaps slower, so the minimum still catches that regression, while one slow
fsync in one sample no longer fails the test.

## 2026-12-06 -- Production-readiness gaps filed, and the first four worked

A review of whether yesnodb is fit for production use found it not yet fit as
a system of record. The engine's correctness testing is strong; what is
missing is operating evidence and some client-facing guarantees. The gaps
were filed in TODO.md. Already filed before: `no-idempotency-key-on-the-write-path`,
`no-session-guarantees-on-the-flight-surface`,
`conditional-operations-are-in-the-go-client-only`,
`fuzz-corpora-are-discarded-and-the-targets-run-nowhere`,
`miri-cannot-reach-the-mmap-unsafe-sites`,
`the-lockfiles-carry-61-known-vulnerabilities` and
`wal-peak-on-a-slow-ci-runner`. New: `production-soak-test`,
`failover-can-lose-acknowledged-writes`, `power-loss-test` and
`timing-bounds-fail-ci-without-a-code-change`.

Then, cheapest first:

**The README contradicted the engine.** It said "There is no compare-and-set
or conditional write"; `no-conditional-write` was closed on 2026-12-01. It now
describes per-ordinal preconditions, says there is still no compare-and-set
on a version, and says only the Go client sends them.

**The checkpoint-gap test compares against the fastest of three plain
checkpoints.** Calibrated by making `Db::checkpoint` sleep 60 ms between
shards: the test fails ( "210 ms against 275 ms" ). Restored, it passed five
of five. The change is inside `#[cfg(test)]`.

**The fuzz targets run, weekly in CI.** A `fuzz` job with `deep`'s trigger
runs every target derived from the directory, `decode_expr` for 1 200 s and
the others for 600 s, `-rss_limit_mb=4096`, the dictionary where there is one,
and the corpus carried in the Actions cache rather than committed. Each target
was run locally with those flags for 20 s first ( `cargo-fuzz` 0.13.2, the
version the job pins ): clean. It has not run on GitHub yet.

**Vulnerabilities: 36 in 20 packages to 30 in 14, High 6 to 5**, by the same
`osv-scanner-action:v2.7.0` image over HEAD and then the working tree.

- The AWS SDK family went to its latest releases together. The `=` pins exist
  to keep the family under the Rust 1.100 floor, and the latest releases
  declare 1.94.1, so the pins moved rather than went. Moving `aws-config`
  alone to 1.9.0 did not compile: two `aws-smithy-schema` versions, two
  `SharedClientProtocol` types. The family is one unit.
- `yesno-server-utils` moved from kube 1.1 to the operator's 4.2 with no code
  change.
- `yesno-operator` swapped the deprecated `serde_yaml` for `serde_norway`; the
  CRD test that compares against the checked-in file byte for byte passed.
- The Go example module took `golang.org/x/net` 0.62.0; the Go client gate
  passed.

**The Bazel repin had a chicken-and-egg step.** `build-e2e-image.sh` builds the
PostgreSQL artifacts inside the image, under `--lockfile_mode=error`, so with
`Cargo.lock` changed the image itself fails to build and the documented repin
command, which runs in that image, cannot be reached. It worked to run the
repin in the previous `yesno-e2e:local` image over a mounted copy of the
working tree, then a plain `update` to normalize the `CARGO_BAZEL_REPIN`
record, then `--lockfile_mode=error` to confirm, all in one container. The
procedure in `.bazelrc` does not say this; it assumes an image that builds.

## 2026-12-06 -- A power-loss test at the operating-system level, calibrated

`power-loss-test` asked for a cut of power, not a killed process. The existing
`fs_crash_server` kills `yesnod` inside the QEMU guest, which leaves the guest
kernel and its page cache alive, so a missing `fdatasync` cannot fail it.

**The harness.** `fs_prepare`'s QEMU launch moved into `boot`, which a reboot
reuses on the same root overlay, data disk and forwarded ports; each later boot
writes its own serial and QEMU logs. `fs_power_cut` drops the `Vm`, whose
`Drop` is SIGKILL and a wait, then boots again, re-mounts the backend's data
filesystem, recreates the tmpfs `/run/yesno`, and starts `yesnod`.
`fs_writer_start(key, start=)` runs a writer **on the host** over the
forwarded Flight port, one ordinal per commit, so the record of what was
acknowledged survives the cut it checks. It syncs the guest first, so that the
only state at risk is the state the writer is racing. `fs_writer_wait` and
`fs_writer_stop` report the acknowledged set, the exclusive bound of what was
sent, and the error the writer stopped on.

**The scenario.** `e2e/filesystems/power_loss.py`, ext4 on LVM, three rounds
cutting after 40, 100 and 160 acknowledgements, the second behind a
checkpoint. Each round asserts that nothing acknowledged was lost, nothing from
an earlier round was lost, and nothing never sent appeared. First run: 41, 102
and 163 acknowledged, each writer stopped on a broken pipe mid-request, and in
two rounds that unacknowledged in-flight commit survived, which is allowed.

**Calibrated.** A temporary harness patch, not committed, preloaded a shim into
`yesnod` that makes `fsync`, `fdatasync`, `msync` and `sync_file_range` return
0 without flushing. The scenario then failed in its first round: "acknowledged
and lost: [0, 1, 2, ...]". So a pass means the flushes are what kept the data.

**What it cannot show.** QEMU's writes land in the host's page cache, which
outlives the cut, so the model is a device that honours flushes. A drive that
reorders or drops its own cache needs block-level replay ( `dm-log-writes` ),
which needs root here; the WSL2 kernel on `vienne.local` is built without
`CONFIG_DM_LOG_WRITES`. ZFS and Btrfs arms are not written yet: `yn_arg` takes
integers only, so the backend is fixed in the file.

## 2026-12-06 -- Conditional rows in the Rust Flight client

`conditional-operations-are-in-the-go-client-only`, the Rust half. The engine
and the server had carried `insert_if_absent`, `remove_if_present` and
`take_first_absent` since 2026-12-01; `yesno-flight`'s own client could not
send them.

**The API choice, and what it protects.** `Ack` is `Copy` with public fields,
and a take's chosen ordinals follow the acknowledgement's sixteen bytes, so
putting them on `Ack` would have cost `Copy` and every struct literal. They
come back instead from a new `apply_conditional`, as `ConditionalAck { ack,
taken: Vec<Taken> }`. `apply` and `stage` accept the two point conditions,
whose acknowledgement is the ordinary sixteen bytes, and refuse a take row
before sending, since accepting it would drop what the server chose. The plain
put path is still strict about an 8- or 16-byte acknowledgement; only
`apply_conditional` reads a tail. `Mutation` gained three variants; the crate
is 0.1.0 and its consumers are in this tree, and the workspace clippy found no
exhaustive match to break.

The `count` and nullable `also` columns are added only when a take row is
present, so every batch without one stays exactly `mutations_schema()`.
`failed_rows( &FlightError )` returns the trailer's row indices for a
`FAILED_PRECONDITION` and `None` for anything else, the Rust shape of Go's
`*PreconditionError`.

**Test and calibration.** `conditional_rows_apply_all_or_nothing_and_report_takes`
runs against an in-process server: point conditions that hold, a three-row
batch failing rows 0 and 2 that leaves row 1 unapplied, a take reporting
`[10, 11, 12]` at row index 1 and writing them under `also`, a take with too
few free ordinals, and `apply` refusing a take. With the `also` column sent as
nulls it fails at the `also` key's membership ( `left: []` ). A first attempt
at that calibration patched a line `cargo fmt` had already reflowed, so the
patch missed and the test "passed" against unmodified code; the second patched
the formatted line. A calibration that does not fail has to be checked for
having applied at all.

## 2026-12-06 -- Power loss on ZFS and Btrfs, and a first soak driver

**Power loss on every backend.** `e2e/filesystems/power_loss.py` loops over
LVM, ZFS and Btrfs, three cuts each, in one guest per backend; all nine cuts
kept every acknowledged ordinal and produced no phantom. The calibration from
the LVM arm was repeated per backend with the same uncommitted harness patch
( a preloaded shim making `fsync`, `fdatasync`, `msync` and `sync_file_range`
return 0 ): ZFS lost 56 acknowledged ordinals and Btrfs 55, each in its first
round. So the copy-on-write backends are not passing because their transaction
groups happen to commit in time; they pass because the flushes are honoured.

**The soak driver.** `e2e/scenarios/soak.py`: a leader, a read-serving standby
and an archive sidecar, a fixed live window per key ( inserts at the top,
removes at the bottom through the new `flight_remove` ), with restarts,
failovers and archive restores on schedules, every key compared with a Python
list after every cycle on the leader, the standby, a promoted node and each
restored copy. A marker key takes one commit per archive start, because a
checkpoint with nothing dirty is not observed as a recovery root. The new
`process_rss` verb reads `VmRSS`. 600 cycles ( 200 restarts, 200 failovers,
300 restores ) found no oracle difference.

**What the soak found, and what it cannot find.**

- *Space under in-process restarts.* Restarting every second cycle grew the
  leader from 0.6 MiB to 38 MiB in 247 cycles and slowed the run until it hit
  its time limit; without restarts the floor held at 0.46-0.59 MiB for 300
  cycles. Reproduced in `yesno-core` alone ( scratch crate
  `.agents-workspace/tmp/reopen-growth` ): reopening every second cycle left
  218 free slabs unused at cycle 100 and grew the images to 12 MiB by cycle
  300, against 164 KiB without reopens. **This is the documented cost in
  `Allocator::new_slab_for`**: a process that reopens a directory it opened
  before neither reuses nor punches the slabs inherited at that open, so that
  a container that outlived the previous instance cannot be overwritten. A
  daemon opens once and strands nothing. So the soak's allocation trend is
  asserted only when no node was reopened, and soaking restarts needs separate
  `yesnod` processes. The 8 MiB swings are the two preallocated WAL files,
  which is why allocation is compared by its minimum.
- *Memory under restores.* Without restores the harness held 50-53 MiB for
  300 cycles. With them it grew 0.1-1.4 MiB per cycle, varying between runs.
  A probe isolates the restore path and shows the retained amount growing
  with the archive's WAL; filed as
  `in-process-restore-memory-grows-with-the-archive`.
- *A harness race.* `disk_usage` failed once in 296 cycles when a sealed WAL
  generation was deleted between the directory listing and its `stat`. A file
  that vanished mid-walk now counts as nothing.

## 2026-12-06 -- The restore memory growth is allocator retention, not a leak

The soak's one leak candidate, resident memory that grew with each archive
restore run inside the harness, was profiled before it was filed for long.

**Isolated first.** A probe scenario ( `.agents-workspace/tmp/restore-rss/` )
archives a leader once and then restores it N times. Listing restore windows
N times is flat. Restoring grows the process: about 30 KiB per restore
against a one-commit archive, about 105 KiB against 400 commits, with the
level 30 MB higher. Opening, writing and closing 300 fresh databases in one
process is flat at 4 MiB, so it is not `Db`.

**Threads are steady.** The first massif run died at valgrind's 500-thread
limit, which looked like a thread leak and is not: sampled natively, the
process holds 7 threads before the restores and 69 from the first restore to
the last. Tokio's blocking pool grows once, to about 60 threads, and resident
memory jumps 40 -> 170 MiB at that moment.

**The heap is flat.** Under massif ( `--max-threads=2000`, 40 restores of a
100-commit archive ) the live heap peaks at about 9 MB during a restore, most
of it tokio's 2 MiB `tokio::fs` read buffers on blocking threads, and returns
to 0.9-1.1 MB after every one, with no upward trend. So nothing is retained;
the resident growth is glibc keeping freed memory in per-thread arenas, which
is also why `MALLOC_ARENA_MAX=2` halved the soak's level. The residual slope
under two arenas ( about 70 KiB per cycle ) is the same mechanism at a smaller
scale. If a long-running process ever needs it bounded, the levers are an
arena cap in the image, a different allocator, or reusing read buffers rather
than `tokio::fs` reads; none is justified by a one-shot `yesnoctl restore`.

## 2026-12-07 -- A soak of one deployed daemon, in the guest

`e2e/scenarios/soak.py` runs its nodes inside the harness, so its restarts
are reopens in one process and strand inherited slabs by design. The question
it could not answer -- does a *restarted daemon* keep a steady live set in
steady space -- needed real processes, and the QEMU guest already has one.

**`e2e/filesystems/soak.py`.** ext4 on LVM, a fixed window per key ( inserts
through the guest CLI, removes through the new `fs_remove`, which uses the
Rust Flight client over the forwarded port because the CLI has no remove ),
one checkpoint per cycle, `systemctl` kill-and-restart every second cycle and
a power cut every fifth, every key compared with a Python list after each
cycle, restart and cut. Two more verbs: `fs_disk_usage` ( `du` of the data
directory and of the control journal, in the guest ) and `fs_server_rss`
( `yesnod`'s own `VmRSS` ). The default size runs in `gate-filesystems.sh` in
about 10 s.

**Results, 300 cycles ( 120 restarts, 60 power cuts ).** No oracle
difference. The data directory settled at 132 KiB by cycle 90 and never moved
again: a restarted daemon reuses what was freed before the restart, which is
the production half of the stranding question and the answer it should have.

**A harness defect it found.** Its first power cut came before anything had
run `sync`, and the guest came back with an empty `yesnod` configuration
( "no database directory" ). `fs_prepare` wrote the config and started the
daemon without syncing, and `power_loss.py` never noticed because its writer
syncs before racing. `fs_prepare` now syncs before starting `yesnod`: a
deployment's configuration is durable before its daemon runs.

**What it surfaced.** `yesnod`'s resident set right after a restart crept
upward, 17.7 -> 18.9 MiB over 120 cycles, although every restart is a new
process. The control journal grew alongside, 2 KiB -> 204 KiB, and `EventHub`
reads all of it into memory at start and keeps it until the file would pass
64 MiB. The memory grew faster than the file ( ~10 KiB against 1.7 KiB per
cycle ), so the attribution is plausible and not proven; filed as
`control-journal-is-held-in-memory`. The operator guide now says to budget
memory for the journal, stating only what the code shows.

## 2026-12-07: the control journal is held encoded, not decoded

**Measured before changing anything.** A scratch crate
( `.agents-workspace/tmp/journal-mem/` ) ran the real `EventHub` for 50
cycles ( open, a checkpoint started and completed through the core sink,
drop, so each reopen also records an interruption ), took those 199 frames
( 139 bytes each on disk ) and repeated them with renumbered sequences to just
under 64 MiB, then counted live heap across `EventHub::open` with a counting
global allocator. 476 462 events held 222 MiB, 3.47 times the file, with a
286 MiB peak during open ( `read_to_end` into a growing `Vec`, and the decoded
`Vec<EventEnvelope>` beside it ). A 4 MiB journal held 14 MiB, the same ratio,
so the cost is per event: about 490 bytes of decoded envelope against 139
encoded. That accounts for most of the guest soak's creep ( about 0.7 of
1.2 MiB ), and at the compaction threshold it was a quarter of a GiB.

**The change.** `HubInner` holds a `History`: the journal's frames byte for
byte, an offset per event, and the first sequence. `Journal::open` reads the
file into a buffer reserved at the threshold ( so appends never reallocate,
and the pages past the file are address space only ), validates and reduces
each event through a callback, and keeps the buffer. `append` and
`replace_with` return the frame they wrote, which the hub pushes.
`subscription` copies the frames after the cursor under the lock and the
subscriber task decodes one at a time as it sends. Before, it cloned every
decoded event under the lock, so a subscriber resuming from 0 held the hub's
mutex, and with it every publish and therefore every core checkpoint event,
for the time it took to clone 222 MiB of structs.

**After.** 68 MiB held at the threshold ( 1.06 times the file; the excess is
the offsets ), and the open's peak is the same 68 MiB. Resident memory, which
is what the reservation could have distorted: +67.8 MiB at the threshold and
+4.4 MiB for a 4 MiB file under glibc ( +232.5 and +14.6 before ), +68.0 and
+8.0 under mimalloc. The guest soak, rerun for 120 cycles on a daemon built
from the change: resident memory after cycle 16 grew 196 KiB by cycle 106
while the journal grew 153 KiB; the same window before grew 500 KiB.

**Kept the whole history.** A subscriber's resume point can be any sequence
the journal still holds, and the protocol already answers anything older
with `ResyncRequired` and the projection, so a shorter in-memory tail would
have been a retention change disguised as a memory fix. Bounded by the file,
the history no longer needs one. The threshold stays a constant.

**Test.** `the_hub_holds_the_journal_file_and_replays_from_any_sequence`
asserts the held bytes equal `events.yev` after appends, after a compaction,
and after a reopen that trims a torn tail, and that a replay after every
sequence from 0 to past the head yields exactly the contiguous sequences
after it.

## 2026-12-07: a drive's volatile write cache, rebuilt from a write log

`power-loss-test`'s device half. `power_loss.py` cuts QEMU, whose writes sit
in the host's page cache and outlive the cut, so it models a device that keeps
everything it was handed. A drive with a write cache promises only what a
flush or a FUA write made durable.

**What made it reachable.** `dm-log-writes` needs root, which the host does
not give us, but the QEMU guest is root, and Ubuntu 24.04's
`linux-image-virtual` ships `dm-log-writes.ko`. So the `logwrites` backend
puts ext4 directly on a log-writes target over the data disk, with the log on
a third disk; the host reads the log file after the guest powers off.

**What the log means, from the target's source.** A write that is neither
flush nor FUA is not logged when it completes: it waits on the target's
unflushed list and is logged, with every other such write, when the next flush
completes, followed by that flush. A FUA write is logged at completion. A mark
is logged when it is sent. So everything before the last flush in a prefix
was made durable by it, a FUA write is durable wherever it is, and every other
write after that flush ( including a flush's own data unless it was also FUA )
was in the cache and may or may not have reached the medium, independently of
the others. Removing the target appends its own `dm-log-writes-end` mark, and
the super block's count is rewritten only on a FUA write or a mark, which is
why the run ends with a mark of its own before the removal.

**The marks are the oracle's clock.** The scenario drops a mark after each
acknowledged batch. The batch's flush completed before the daemon
acknowledged it, so the flush is in the log before the mark: any state built
from a prefix that passes the mark must hold the batch. A state may hold the
batch in flight at the point, and nothing later.

**Results.** 155 entries after the daemon started: 89 cached writes, 16 FUA
writes, 21 flushes, 13 flush-and-FUA. The daemon flushes every commit, so most
flushes cover one or two writes; the scenario therefore takes its cache-loss
points at the flushes with the most writes waiting ( 6-7 here ), and its
acknowledgement points right after a mark with nothing kept. 8 states pass in
~26 s in the gate. **Calibrated** with the no-op `fsync` family preloaded into
`yesnod` ( against the first version of the point selection, which spaced the
points evenly ): it fails at its first state with all 480 acknowledged
ordinals lost.

**Two harness defects found on the way.** On aarch64 the guest's virtio-mmio
disks are numbered in reverse declaration order, so the root disk is `vdb`
beside one data disk and `vdc` beside two; `guest_root_device` now takes the
disk count. And a seeded subset drawn from the low bit of xorshift kept 7 of
7 writes for seed 0; it is splitmix64 now.

**Not modelled.** Reordering across a flush, which a drive may not do; ZFS
and Btrfs under the same log ( ext4 only ); Windows.

## 2026-12-07: ZFS and Btrfs under the write log

`device_cache.py` now runs on `logwrites-ext4`, `logwrites-zfs` and
`logwrites-btrfs`, the filesystems `power_loss.py` runs on: 24 states pass in
~77 s. Each setup checks, before any data is written, that the filesystem is
on `/dev/mapper/logged` and not on the disk under it, because ZFS and Btrfs
find devices by scanning and both disks carry the same signature; a
filesystem that opened the raw disk would write around the log.

**What the logs look like.** After the daemon starts, ext4 logs 89 cached
writes against 21 flushes and 29 FUA writes; ZFS 178 cached writes and 35
flushes with no FUA at all, so its cache-loss points hold 34-56 writes no
flush had covered, against 6-7 on ext4; Btrfs 162 cached writes, 31 flushes
and 31 FUA writes. Btrfs leaves one write that no flush follows after
unmounting, which the target logs only when it is removed, after the
scenario's closing mark; the stop now accepts writes that are neither flush
nor FUA after that mark, since they promise nothing.

**Calibration, per new arm, with the `fsync` family preloaded as no-ops.**
Btrfs fails at its first state with all acknowledged ordinals lost. ZFS
passes its first three states, all late in the log, because its own
transaction-group commit wrote the data out within seconds whatever the
daemon did; it then fails at the state just after the first
acknowledgement, where `yesnod` refuses to start with "both manifest slots
are unreadable". That is the daemon declining a database whose creation never
reached the disk, rather than serving it empty, and it fails the test as it
should.

## 2026-12-07: two `yesnod` processes in one guest, and a standby that could not come back

`production-soak-test` asked for replication and failover between separate
processes. The guest now runs a second daemon, `yesnod-1.service`, with its
own configuration, ports ( Flight 50061, control 50062, both forwarded to the
host ), control socket, control journal and data directory on the root
filesystem. `e2e/filesystems/replication.py` makes it a read-serving standby
of node 0 and cycles: writes and removes on the leader, a checkpoint, both
nodes compared with the oracle ( the standby awaited ), then a power cut, a
failover ( stop the leader as the fence, SIGUSR1 the standby, require a
higher term, wipe the old leader and bootstrap it as the new standby ), or a
kill of either node. 60 cycles: 16 failovers, 16 kills, 12 power cuts, no
oracle difference, 172 s; the default size runs in the gate in ~17 s.

**The bug it found on its first run.** The standby re-bootstrapped three
seconds after catching up ( see below ), and then retried "database ... is
already open by another process" for as long as it ran, answering every read
with "rebuilding". The holder was the standby itself: `GuardedFlight` caches
one `YesnoFlightService` per database so leases and write transactions
survive between calls, and the cached pair holds an `Arc<Db>`. The follower
empties the slot to rebuild, but the cache is only replaced when a request
finds a database in the slot, which needs the reopen, which needs the lock the
cache holds. So any read-serving standby that had answered one read and then
had to re-bootstrap stopped serving until restarted. The in-process soak never
saw it because it asserts zero re-bootstraps and never got one.

**The fix.** `FollowerStatus` carries `CloseHooks`; `GuardedFlight::new`
registers one ( holding the cache weakly ) that empties the cache, and
`close_for_rebuild` runs the hooks right after taking the database out of the
slot, so no request can rebuild the cache in between. Pinned by
`guard::rebuild_tests::a_rebuild_reopens_a_database_a_read_had_cached`, which
fails with `AlreadyOpen` when the hook call is removed. After the fix the
scenario passes, re-bootstraps included.

**Why the standby re-bootstrapped at all.** The leader's retention floor is
consumed by each checkpoint, by design, so a checkpoint between two of a live
standby's acks cuts the log it still wants ( cursor 2096 against a retained
log starting at 3168 ). Filed as `a-checkpoint-between-two-acks-cuts-a-connected-standby`
for the maintainer; it is correct, and costs a full shard copy each time.

**Harness notes.** A follower's role is in its control journal from earlier
processes too, so a follower is ready when its role says so *and* it answers a
read. After a power cut every node is started before any is waited for,
leaders first, because node 0 may be the follower by then. `yesno get` prints
its header on stderr, which `fs_await` keeps out of the ordinals.

## 2026-12-07 -- The archive fence flake was the fixture, and it hid a self-fence

**The flake.** `archive_reclaim.py` failed once in `gate-filesystems.sh`. The harness had fenced the sidecar with an unconditional PUT of a foreign `writer.pb`. No renewal was refused afterwards, and a sweep reclaimed the first base (`delete=7`). The Winterbaume log showed every later `writer.pb` PUT answered 200.

**The cause.** A probe released 8 threads at once, each a PUT with `If-Match` on one fresh ETag, for 200 rounds against `winterbaume-server` 0.2.11 in the E2E image. No round had exactly one winner, and most had all eight (1 372 wins over 200 rounds). The check and the write are two steps. So a renewal in flight when the fence landed could pass its check before the fence and write after it. The sidecar renews often, every 2 s from the sweep, every 10 s from the lease loop, and on every state publication, so overlapping that window once is unsurprising. `fs_archive_fence` now reads the lease back one second after writing it, far longer than a put takes, and writes it again until the foreign owner has survived.

**What it hid.** On a store whose compare-and-swap is atomic, the same concurrency hurts the sidecar itself. The lease loop, the retention loop and every `publish_state` each renew from the one shared `lease_version`. Two renewals that read the same version race, and the loser was mapped to "archive writer lease was fenced by another owner", which ends `writer_lease_loop` and with it the process. A renewal cancelled after its put landed does the same: `abort_all` on a rebootstrap leaves a version behind that the store has moved past. Winterbaume let both losers win, so no E2E run could see it. Two failing unit tests showed it: three concurrent renewals over a `ThrottledStore` with 20 ms puts, and a renewal after the stored version was rolled back one step.

**The fix.**
- Renewals and the release hold an async mutex across the whole read-swap-store.
- A refused swap re-reads the lease. If it still names this owner, the version was only stale, and the renewal swaps once more against what it read.
- A lease naming anyone else is refused as before. The new test `a_renewal_after_another_owner_took_the_lease_is_fenced` pins that.

The owner id is 16 random bytes per process, so "names this owner" cannot be satisfied by a taker.

**Sabotage.** With the mutex removed, only the concurrency test fails. With the re-read removed, only the lost-result test fails.

**Not proven.** The original E2E failure was not reproduced on demand; it is a race of a few milliseconds. What is shown is the mechanism, and that the harness now checks for it.

**Left open.** The fixture's non-atomic swap means the guest can only exercise every conditional write the archive relies on sequentially. It is recorded as `winterbaume-conditional-put-is-not-atomic`; reporting it upstream is the user's decision.

**Aside.** The guest's clock read 2026-10-15 while the host's read 2026-12-07. Retention compared guest-stamped times, so the skew did not matter here, and it was not chased.

## 2026-12-07 -- The archive in a long loop: no periodic base, and a restore racing reclamation

`e2e/filesystems/archive_soak.py` is new. It runs `yesnod` on ZFS with the real sidecar archiving to Winterbaume, under a 12 s retention window and a 4 s base interval. Each cycle churns a live set, checkpoints, and waits until the archive's cursor total reaches the leader's WAL end, summed from `Replication.Status`. Every 15 cycles it does a restore drill: the newest archive state goes into node 1's directory, and that node is started as a leader of its own while node 0 and the sidecar keep running.

**No base was ever taken in steady state.** Reading the sidecar before writing the scenario showed that a base was rooted only at first activation, on a new term, or when the leader no longer held the WAL from the base on. The backup guide said ordinary checkpoints do not take one "because doing so would discard older recovery coverage", yet told operators to weigh "how often a new base is rooted". That frequency had no knob. With one base, every WAL object is reachable, so no window reclaims anything, and a restore to the present replays the archive's whole life.

`--base-interval DURATION` now requests a base, without resetting cursors, at the first completed checkpoint once the newest base is that old. That is the path the initial base takes. `publish_captured_base` already accepts it, because a server snapshot's WAL end is never below what was archived. The age is measured from publication, not from the manifest's `checkpoint_time`. That time is the last commit's, so on a quiet database every base would be due again at the next checkpoint. A base found at start falls back to its `checkpoint_time`. The default is off, and a window without an interval logs a warning; whether to default it is `base-interval-default`.

**A restore of a live archive failed.** At cycle 75 of the first full run the drill died on a GET of `wal/0000/...66800-...66848.wal.pb`. The base the restore had chosen started near LSN 150 000. `load_wal_descriptors` lists the whole term's WAL and then GETs every descriptor, and a reclamation pass deleted old ones in between. `list_bases` and `inspect` have the same list-then-get shape. `ArchiveStore::get_listed` now maps NotFound to `None`, and all three skip such an object. That is safe for the same reason an undecodable descriptor is already skipped: `chain_objects` refuses a chain with a hole. A manifest gone after the listing belonged to a base outside the window, so it is no longer a recovery point. The test is `objects_reclaimed_after_the_listing_do_not_fail_a_restore`: a store whose listing also names objects deleted after it was taken, written without `async_trait` so the workspace manifest Bazel reads does not change. Reverting either the WAL path or the manifest path fails it.

**A bound that did not hold, and what replaced it.** The scenario first asserted, every cycle, that the store held no more base manifests than the window spans. `KEEP // BASE + 2` failed at 6 manifests against 5, because it left out the 2 s between passes. `ceil( ( KEEP + PASS ) / BASE ) + 2`, from bases at least an interval apart, then failed three runs out of three at 7 against 6, each a few cycles after the restore drill at cycle 75. In those runs reclamation stopped for several seconds: objects grew from about 1 030 to 1 110 with 6 manifests held. After the image was rebuilt with the port reservation below, six runs never exceeded 5. That is the only change between the two images, and I cannot connect it to reclamation, so the stall is **not explained**. What the failures do show is that a count held at every instant depends on how far the passes lag, and they lag while a capture holds the gate or a restore drill shares the store. That makes it a timing bound of exactly the kind `timing-bounds-fail-ci-without-a-code-change` warns about. The scenario now asserts convergence instead: once the writes stop, `fs_archive_bases` waits until reclamation leaves only the newest base, which fails if retention never catches up and prints the sidecar's journal when it does. It still asserts that the first base is reclaimed mid-run. The per-cycle maximum is printed, not asserted. The gate runs 60 cycles, so the object-growth comparison, which needs 90, runs only at full scale.

**Address already in use.** A restore drill also failed once because node 1's control port, 50062, was held. The guest's ephemeral range, 32768-60999, covers every listener port, and an outbound connection, the sidecar's to S3 or a CLI call, can hold one as its local port when a daemon restarts. The harness now reserves the four ports with `net.ipv4.ip_local_reserved_ports`, also in `sysctl.d` so a power cut's reboot keeps it. A deployment whose ports lie in that range needs the same.

**Measured.** In a 90-cycle run the object count rose to about 790 by cycle 50 and then stayed flat (787 at cycle 75), and the base generation rose about once every 10 cycles.

## 2026-12-08 -- The reclamation stall was the pass abandoning itself

The entry above left one thing unexplained: in three `archive_soak.py` runs, reclamation stopped for long enough to hold 7 base manifests. It also put the stall in the wrong place. Rereading those logs, the stall did not start after the restore drill at cycle 75. In `rep-a`, one manifest was reclaimed at cycle 52 and **none after it through cycle 82**, while the base generation went from 4 to 8. Passes still ran and deleted a few dozen WAL objects now and then, but never got past the second base.

**The cause.** `gc::collect` reads `state.pb`, surveys the prefix, then reads `state.pb` again before its first delete, and abandons the pass if the two reads differ at all ("archive state changed while reclamation was planning; retry"). The check exists so a pass that began before a rebase cannot delete the root the rebase just published. But the sidecar publishes `state.pb` for every WAL object it uploads and every control-plane event, and the cursors, their chain tips and `event_sequence` change with each one. A pass that overlaps one of those publications is abandoned. Whether it overlaps depends on how long the survey takes against how often WAL is uploaded. The three failing runs did a cycle every 0.43 s, so a WAL upload and a state publication every 0.43 s; the passing ones mostly ran at 0.55-0.72 s. On a database taking writes faster than its survey runs, reclamation could stall indefinitely, with `yesnod_archive_reclamation_failures_total` climbing and nothing else wrong.

**Seen in the guest, on the image from 2026-12-07.** A copy of the scenario that ends by dumping the sidecar's journal found an abandoned pass in the last 100 lines of one of two 90-cycle runs. The stall did not recur in those two runs; the abandonment did.

**The fix.** The re-check now asks whether the state *roots the archive as planned* ( `gc::roots_as_planned` ): schema version, database UUID, active base manifest, term, base generation and writer must be equal, and each WAL cursor must have stayed with the same chain tip or advanced. Advancing a cursor only appends WAL above everything the listing holds, and the plan deletes only listed objects, so forward progress cannot make a plan wrong. A cursor that went backward, or stayed put with a different chain tip, means the history was rewritten, which only a rebase does, so it still ends the pass. The message is now "archive was re-rooted while reclamation was planning".

**Tests.** `a_pass_deletes_while_the_archiver_advances_its_cursors` and `a_pass_is_abandoned_when_a_base_is_published_under_it` drive `collect` over a store that rewrites `state.pb` each time the pass reads a base manifest, between its two state reads. Restoring the exact-equality check fails the first; disabling the check fails the second. `only_forward_progress_keeps_a_plan` covers the predicate field by field. The store wrapper the restore race test used is now `fixture::Interposed`, shared by both, with a `before_get` hook added.

**What this does not change.** The scenario keeps its convergence check rather than going back to a per-cycle manifest bound. A pass is still skipped while a base capture holds the gate, so the count at any instant still depends on how far the passes lag, only less.

**Also noticed.** The guest's clock reads 2026-10-15 while Winterbaume stamps objects with the host's 2026-12-08, so `oldest_live` in the guest's `archive gc:` lines is two months after the horizon. Planning is unaffected: it places bases by `checkpoint_time`, which comes from the guest. In production the same skew would make `oldest_live` disagree with the sidecar's clock by however far the two clocks are apart. That is expected, since a lifecycle rule runs on the store's clock.

**A timing dependency of my own, found by the next gate run.** With the fix in, `gate-filesystems.sh` failed `archive_soak.py` on "the first base outlived a window it fell out of long ago". That run did 60 cycles in about 20 s, the fastest yet. The first base can be reclaimed only once the window has passed the second base, which comes `BASE_SECS` later, so that takes about `BASE_SECS + KEEP_SECS` plus a pass, roughly 18 s. The scenario checked for it right after its last cycle, which made the check depend on how fast the host ran a cycle. The loop now runs past `CYCLES` until the first base is gone, and fails at four times `CYCLES`. The claim is unchanged: the first base is reclaimed while writes go on. Three runs passed in 60 or 61 cycles. With `base_secs=100000` it fails, now with "the first base outlived 240 cycles of writes".

## 2026-12-12 -- PostgreSQL readers, archive fencing and the WAL peak

Closed `multiprocess-read-only-reader`. The engine already registers foreign readers and exposes the checkpoint published at open. PostgreSQL still needs a live daemon for its supported transports. Its `data_dir` refusal now points to `endpoint` and `socket`, with a regression test.

Closed `winterbaume-conditional-put-is-not-atomic` by documenting the fixture limit in TESTING.md. The guest retries a foreign lease until readback confirms it stuck. Five lease tests passed against the in-memory store, which supports atomic conditional writes. No upstream report was filed.

Folded `timing-bounds-fail-ci-without-a-code-change` into its last open case, `wal-peak-on-a-slow-ci-runner`. A delayed fourth checkpoint reproduced the peak locally even though both shards rotated. The construction and controls are in `LTM/wal-mvcc-durability-and-concurrency.md`. Added per-interval diagnostics and kept the workload and bound unchanged. The original CI run lacks the data to attribute its peak.

The first PostgreSQL regression called `transport::open` in the standalone unit binary. Linking the live transports pulled in PostgreSQL backend symbols such as `CurrentMemoryContext`. The check now runs in `fdw_plan.sql` and pins the planning warning and execution error. Both PostgreSQL 17 and 18 passed. The workspace gate passed with the Java client skipped because the host lacked `javac`. Running the checkout's Java client gate with the E2E image JDK and running `scripts/gate-java.sh` against the live server both passed.

## 2026-12-12 -- Reclamation with a busy writer and competing archive owners

`a_busy_checkpoint_reclaims_the_preceding_wal_generation` uses the existing checkpoint hook to insert after each of two watermark samples. A large generation must survive the first cut, disappear at the second and leave enough WAL to recover the last insert. The reopened set must match all 4,098 ordinals. This exercises the mechanism behind the uneven-interval reproduction independently of the timed test, whose budget remains unchanged.

`only_one_contender_can_replace_the_same_expired_lease` gives two independent archive handles the same throttled in-memory store. After the previous owner releases its lease, one contender must win and renew. The other must fail at the conditional PUT. A live-owner refusal during GET would let sequential execution pass without testing the race. All six lease cases passed.


## 2026-12-19 -- Residue arms for interleaved views

**Where it came from, stated honestly.** The user asked whether the preprint "Arithmetic tensor geometry" ( OpenAI, 2026-12-09 ) had an application here. Its theorems are **lower bounds** on tensor networks over shared indices, stable under a small error and under an error divisible by `2^q`. They yield no encoding, and nothing in them moves the `log2 C( n, m )` floor that `LTM/compression-models-and-space-economics.md` already measures against. Its appendix supplied the one useful idea, and that idea comes from Forney and Trott's earlier work rather than from the new theorem: a set that is a coset of a subgroup has a closed-form minimal structure. The coset relevant to this crate is the residue class `{ o : o mod n == r }`, and **an interleaved view constituent is exactly that class**. The paper is not needed to justify anything below.

**The question, and the instrument.** Before the change, `view_cardinality` and `view_select` under `Interleaved` sent every stored ordinal through `View::logical_of`, a 64-bit `%` and `/` each, and so did the batch `view_cardinalities` at every arity but 2, 4 and 8. The question was whether a per-container residue kernel beats that walk. It was answered outside `src/`, by a standalone crate at `.agents-workspace/tmp/stride-coset/` with a path dependency on `yesno-core`. The construction, so it can be rebuilt: 64 chunks starting at prefix 1 001, chosen so the chunk phase `( prefix << 16 ) mod n` varies; six shapes, scattered at 0.5 %, 5 %, 25 % and 50 % ( arrays at the first two, bitmaps at the last two ), and bursts of 64 at 25 % and of 4 096 at 50 % ( runs after `optimize` ); moduli 2, 3, 4, 5, 6, 7, 8, 12, 16, 24, 64, 100 and 1 000, with residue 1 timed. Before any timing, it asserted agreement with `view_cardinality` and `view_select` on residues `0..min( n, 9 )` of every modulus and shape. Timing was best of five ~40 ms batches. There were three runs on an AArch64 host with 20 cores at load average 5-7, unpinned; the spread was narrow next to the ratios.

**Prototype ranges over three runs** ( shipped walk / prototype ):

| shape | one count | one extraction | every count |
|---|---|---|---|
| arrays ( 0.5 %, 5 % ) | 6.4-53x | 1.1-1.8x | 0.3x at `n = 24` to 16x at `n = 2` |
| bitmaps ( 25 %, 50 % ) | 85-1 923x | 1.1-15.7x | 0.5-0.95x at 2/4/8 ( the SIMD arm wins ); 3.2-56x elsewhere |
| runs of 64 | 44-49x | 2.8-49x | 0.6x at `n = 64` to 21x |
| runs of 4 096 | 2 017-2 425x | 2.5-1 114x | 31.6-1 010x |

Two rows mattered for the design. In the batch, `n` independent masked passes lose to one walk when `n` is large and the bitmap sparse, so the batch arm needs an admission test. They also lose to the SIMD owner-mask arm at 2/4/8, which therefore keeps precedence. And `n` independent closed-form run counts lose at `n = 64` on short runs, which is why the shipped batch run arm is not `n` passes but a single one ( below ).

**What shipped**, all private to `view/`, so **no public API changed**:

- `view/coset.rs`: `Residue`, with `count` and `select_into` per container. A bitmap takes a repeating mask of `n / gcd( n, 64 )` words for `n <= 64`, and probes the `65 536 / n` positions above that. A run is closed form, and extraction emits consecutive logical ordinals as a range. An array takes Lemire's `fastmod`, or a mask for a power of two. An unaligned store-backed bitmap takes the value test. Logical ordinals come from an exact division: shift out `n`'s power of two, then multiply by the odd part's inverse mod `2^64`, found in five Newton steps.
- `view_cardinality` and `view_select` take it for every interleaved view. Extraction now builds through `from_sorted_slice` instead of `from_iter_unsorted`, because its output arrives ascending.
- In the batch, `add_view_cardinalities` ( and with it `stream_view_cardinalities` and the whole-chunk part of `stream_view_ranks` ) keeps the 2/4/8 SIMD arm first. It then takes `add_run_residues` for every run chunk: one shared `len / n` addend plus `len mod n` individual increments, which is never more work than the walk at any `n`. And it takes `n` residue masks for a bitmap when `bitmap_batch_pays( n, len )`, meaning `n * 1 024 <= len * WALK_STEP_IN_WORDS`.
- **`WALK_STEP_IN_WORDS = 4` is a measured cost ratio, not a knob.** A walk step cost 2.1-2.9 ns, and a masked word 0.14 ns at `n = 64` but 0.55 ns at `n = 3`, where a three-word period vectorizes worse. So the ratio is 4-16, and 4, the low end, errs toward the walk: it declines sparse bitmaps at large `n`, which the per-word costs predict would lose. That is a prediction; no such case was in the corpus.

**`benches/view.rs`, one Criterion run each side, the same afternoon.** The `cardinalities` group gained arities 3, 6, 12, 24 and 64 **before** the change, so these rows are an A/B of the shipped function:

| row | before | after |
|---|---|---|
| `view/select/interleaved` ( 4 sets ) | 2.138 ms | 345.2 µs |
| `view/cardinality/interleaved` | 1.866 ms | 1.837 µs |
| `view/cardinalities/interleaved_3` | 1.384 ms | 32.92 µs |
| `interleaved_6` | 2.004 ms | 61.89 µs |
| `interleaved_12` | 2.114 ms | 120.5 µs |
| `interleaved_24` | 2.071 ms | 240.9 µs |
| `interleaved_64` | 1.175 ms | 150.0 µs |
| `interleaved_2` / `_4` / `_8`, blocked rows | 4.47 / 5.44 / 10.0 µs | unchanged |

`interleaved_64` is cheaper than `_24` because its mask period is one word, against three.

**Tests, and the sabotage that showed they measure something.**

- `view::select::tests::the_residue_arms_agree_with_the_generic_walk` diffs every arm against `for_each_logical`. It covers 18 arities, including 1, 63, 64, 65, 65 535, 65 536, 65 537, `1 << 20` and `u32::MAX`, over sources holding all three kinds, a bitmap below `ARRAY_MAX` kept by demotion hysteresis, and ordinals at the ceiling. It asserts that the batch both admitted and declined a bitmap.
- `tests/proptest_oracle.rs::interleaved_residue_arms_match_independent_rows` checks against a `%` / `/` `BTreeSet` oracle, covering `view_cardinality`, `view_select`, the batch, `stream_view_cardinalities` and `stream_view_ranks`.
- `interleaved_cardinalities_accept_an_unaligned_shared_bitmap` now covers arities 3, 5, 64 and 100, so the value-test fallback is executed.

Seven injected bugs, run one at a time from a byte-identical backup: ignoring the chunk phase, dropping the shared run addend, an off-by-one in `count_le`, ignoring the mask period, dropping the power of two from the exact division, starting the probe one late, and an empty unaligned fallback. **Every one turned the property layer red, and all but the last turned the unit test red too.** The unit test cannot see the last because in-memory bitmaps are always aligned, which is exactly why the integration test was widened.

**Two things the fixture guards caught.** The first unit-test draft asserted that all three kinds were present and failed: `from_iter_unsorted` never builds a run container, so the run arms would have gone untested while every comparison passed. In the property test, a "sparse bitmap the batch declines" of 4 000 values turned out to be an array, and it is now 5 000 values with the bitmap prefixes asserted.

**Decided against, the same day.** A public stride `Expr` leaf ( `TODO.md` `stride-residue-expr-leaf` ) is deferred until a caller asks. A *stored* stride container kind was rejected outright: no corpus evidence, no portable Roaring spelling, and 9 -> 16 kind pairs.


## 2026-12-20 -- `a_gap_is_taken_between_shards_and_not_by_the_default_path` under Valgrind

A local `scripts/valgrind.sh` run, done to cover the deep job for `ba8d5fd` before the weekly CI timer, failed one test. It was this one, and Valgrind found **0 errors in every binary**, `yesno_core` included. Only the relative timing assertion failed, `plain + gap * 2 < staggered` ( `db/mod.rs`, the last assertion of the test ). The lib binary took 7 326 s under Valgrind on a host at load average 5-7, so both checkpoint timings were inflated many times over, and the fixed 120 ms margin no longer separates them. **This is the fourth recorded failure, and the first since the fastest-of-three mitigation.** That mitigation absorbs one slow fsync. It does not absorb a uniform slowdown of the plain path, which an instrumented run is. `valgrind.sh` keeps only the panic location, so the two durations were not captured.

It is not caused by the residue-arm change: the test touches checkpointing only. The same commit's AddressSanitizer run ( `cargo +nightly test -p yesno-core --lib --tests` ) passed. **Left as is and put to the maintainer**, as before. Two options keep the test's power. Exclude this one test under Valgrind, since a timing claim is not what Valgrind is for. `valgrind.sh`'s `SKIP` list names whole binaries ( `concurrency` ), so this would need a `--skip` test filter on the `yesno_core` run rather than an entry there. Or scale the margin by a measured unit of the plain checkpoint's own work, rather than a fixed 60 ms.


## 2026-12-30 -- Conditional writes in the Python and Java clients, checked before commit

The Python and Java conditional-write work, the `take_first_absent` ceiling fix and the PostgreSQL pre-commit guard sat uncommitted from 2026-12-12. Before committing them they were checked as follows. `TODO.md`'s `conditional-operations-in-remaining-clients` points here for the live checks, which that session did not record.

- **Python**: `yesno-flight-python/gate.sh` passed: ruff, mypy, 129 tests including `tests/test_conditional.py` against a real `yesnod`, and the wheel. **The project's own `.venv` cannot run that gate.** It was created when the checkout lived at `~/src/yesno`, so every console script's shebang names an interpreter path that no longer exists, and `uv run mypy` fails with "Failed to spawn: mypy". That was the gate failure recorded on 2026-12-19. The run used `UV_PROJECT_ENVIRONMENT` pointing under `.agents-workspace/tmp/` instead, and the `.venv` was left alone. Recreating it fixes the local gate.
- **Java**: this host has a Java 21 runtime without a compiler, so Gradle refuses the toolchain. Both checks therefore ran inside `yesno-e2e:local`, which has JDK 21. `scripts/gate-java.sh` ran `e2e/java/client.py`, which passed with 15 verb calls. `yesno-flight-java/gate.sh` ran as the invoking user, with `GRADLE_USER_HOME` under `.agents-workspace/tmp/`, so nothing root-owned lands in the tree. It passed: compile, unit tests and javadoc.
- **Core and PostgreSQL**: covered by `scripts/gate.sh`, and by `gate-pg.sh`, `gate-mysql.sh` and `gate-search.sh` over the working tree that held them, on 2026-12-19 and 2026-12-20.

## 2026-12-30 -- OSV findings: 48 to 32

The full osv-scanner run on `main` does not fail by design, and it had 47 open code-scanning alerts. A local scan with the workflow's own image, `osv-scanner-action:v2.7.0 --recursive`, over a `git archive HEAD` export found **48 vulnerabilities in 19 packages**. The scanner exits 1 whenever it finds anything, and its JSON is followed by an `Exit code: 1` line, so parse it with `raw_decode`.

Cleared by targeted updates, never a bare `cargo update`:
- `serde_json` -> 1.0.157 in both Rust lockfiles.
- `tantivy` 0.26.1 -> 0.27.0, which clears `lru`. The 0.x minor jump needed no change in `yesno-tantivy`.
- `grpc` -> 1.83.2 and `golang.org/x/net` -> 0.64.0 in both Go modules.
- `pyarrow` -> 27.0.0, by raising the Python client to 3.11, as the user decided. No `pyarrow` release that fixes the finding supports 3.10.

`MODULE.bazel.lock` was re-pinned by the copy-and-mount procedure in `.bazelrc`. A set comparison of `<repo>__<crate>-<version>` tokens between the old and new lock showed exactly the lockfile changes, in `crates`, `crates_pg17` and `crates_pg18`. A line diff is useless for this check, because it drags in every crate that merely lists a changed one as a dependency.

The rescan found **32 vulnerabilities in 12 packages**. Everything left is upstream, needs a migration, or has no fixed version. `TODO.md` `the-lockfiles-carry-61-known-vulnerabilities` lists each with its path. Two of them are dev-only, and the fix for both belongs in winterbaume rather than here. Its newest `winterbaume-core` still takes `aws-config` with default features, which locks the legacy rustls 0.21 / h2 0.3 stack, and its newest `winterbaume-ec2-generated` still requires `quick-xml` ^0.37.

## 2026-12-31 — Single writer and shared object-store readers

Measured four synthetic workloads on d157055. All 52 sparse generations reopened and passed membership probes once standalone trailer records were included. Prefer packing live changes over shipping entire slabs. [Construction, results and independent blob WAL proposal](./LTM/swmr-object-storage.md). Remote latency remains unmeasured.

## 2026-12-31 — Test plan for append-only WAL blobs

Compare arbitrary reads against a byte vector across small uneven appends, offload boundaries, nonzero bases, retention and recovery cuts. Inject lost KV responses and failures around object publication. Check stale epochs, duplicate IDs, conflicting offsets, full tails and damaged objects explicitly. Check persistent reopen and verify immutable prefixes survive forks. Database commit resolution and deployed S3 throughput remain separate integration work.

## 2026-12-31 — Quality gate for yesno-blob

Local gate passed. Six protocol tests cover byte ranges and forks at every cut of a small uneven stream, errors around KV publication, takeover during upload, corruption, offset overflow and scanner replay across a split header. A temporary combined mutation bypassed checksums and failed CAS handling, corrupted reads and broke offset addition. All six tests failed and passed after restoration. Fixed an unused import flagged by workspace Clippy. Formatting and yesno-core tests passed. The Bazel repin and lockfile error-mode check in the E2E image reproduced the existing lock. Winterbaume smoke passed with FileKv. The engine still uses its local WAL. See TODO for distributed KV, retention and integration.

## 2026-12-31 — Shared reader milestone test plan

Use real snapshots and compare all loaded ordinals to in-memory sets across publication, deletion and compaction. Exercise competing writers, damage before installation, expiration, stale refreshes, concurrent readers and bounded payload caching. For writer recovery compare reopened multi-shard state after destroying the dependence on the source directory. Use the existing Winterbaume image to measure publication and reader lag. No KV access in snapshot tests. Cloud service latency remains deployment-specific.

## 2026-12-31 — Quality gate for shared object storage

Implemented shared immutable generations and optional remote WAL recovery as embedded libraries. Snapshot publication and reads require only object storage. The native reopen path appends EpochFence records, so comparing the reopened length directly to the original recovery cut was incorrect. Takeover accounts for these new records. Claude reviewed the milestones in pane %71. Its provider test finding was reproducible. With valid WAL state on a provider ignoring conditional updates, removing the startup KV check let a rejected takeover advance HEAD from term 1 to 2. Restoring the check preserved the original writer and the regression now verifies the provider error.

Workspace Clippy with all targets and features, formatting, 1311 core tests, 22 storage integration tests and the storage doctest passed. The default snapshot build passed separately. Rustdoc with warnings denied, repository consistency scripts and the Bazel lock check passed. The S3 emulator run measured 2.80 to 2.89 seconds p99 from acknowledgment through verification. All six SIGKILL cases recovered the expected cut, including a commit whose reply never arrived. See [construction, observations and limits](./LTM/swmr-object-storage.md). Production qualification, scaling and retired WAL cleanup remain in TODO.

## 2026-12-31 — Test plan for remote group commit

Use storage integration tests with paused time, bounded channels and controlled root CAS pauses. Check request, byte and deadline triggers, cancellation, FIFO mutation order and barriers. Recover while a whole group is blocked before or after the commit point and compare every key to the acknowledged prefix. Exercise immutable object replay across checkpoint and takeover and fail closed on damaged data. Real provider timing needs a separate deployment.

## 2026-12-31 — Quality gate for remote group commit and direct objects

Local checks passed. Both remote paths use the group worker above the shard blobs. Each group is one native version and one conditional commit point across shards. See [design, Lance trade-offs and reproducible emulator run](./LTM/swmr-object-storage.md#group-commit-and-direct-object-wal). Claude reviewed the steps in pane %71. Changes from review included unique root binding, scoped direct objects, bounded concurrent reads, a queued byte budget and independent publication ownership.

QG 1 passed workspace Clippy with warnings denied, formatting, 1311 core tests, 30 storage integration tests and a doctest. The default feature build, standalone blob tests, rustdoc and Bazel lock verification also passed. Standalone compilation exposed a missing Tokio sync feature. Expanded lost-response injection exposed an unresolved immutable snapshot PUT. Explicit feature selection and readback fixed both.

QG 2 and 3 passed. The native transaction preserves FIFO mutation order and validates ordinals. Integration tests interrupt commits at both sides of the root on both backends and cover cancellation, takeover and failed automatic checkpoints. Forcing single-request groups failed the paused-time test at zero versus five milliseconds. Restoring grouping made it pass. These are in-process interruptions. The earlier process-kill experiment covered the ungrouped KV path.

QG 4 through 7 have no new kernel, buffer, core codec or unsafe code. QG 8 and 9 passed documentation and repository checks. Scaling, real S3 qualification and safe reclamation remain in TODO.

## 2026-12-31 — Test plan for generic conditional KV and Redis

Exercise capability negotiation, missing versus empty keys, binary ranges, conflicts, length guards and mutations against a real disposable Redis instance. Check the persistence barrier, restart and takeover. Interrupt transactions on either side of the group commit point with a deterministic generic KV fixture and check that every previously acknowledged batch survives. Verify offload, checkpoint and recovery against the same native sets. Automatic Redis failover and cluster partitions are outside this single-primary deployment.

## 2026-12-31 — Quality gate for transactional KV tails and Redis

Local checks passed. Redis plugs into Kv. The optional generic transaction path appends shard suffixes and installs the root atomically. WAL recovery requires the stored capability. CAS-only adapters retain the old layout. RemoteDb::offload now takes mutable access to switch the root. Claude reviewed each step in pane %71. See [design and five-run comparison](./LTM/swmr-object-storage.md#transactional-kv-tails-and-redis).

QG 1 passed workspace Clippy, formatting, 1311 core tests, 35 storage integration tests, one doctest, default snapshot tests and four dedicated Redis tests. The Docker gate killed Redis during marker writes and AOF replay recovered all acknowledged batches. This covers process loss. Disk failure, host loss and failover remain outside this evidence. The first Bazel repin used an inaccessible mount. A fresh copy with an explicit readable mount and a manifest check passed repin and error mode. Verified that the resulting lock records the current workspace manifests and Cargo.lock.

QG 2 and 3 passed. Skipping receipt synchronization deliberately broke the interruption test. Restoring it passed both sides of the group commit, offload and checkpoint boundaries. Tests also cover competing clients, capability mismatch, corrupt tails, spill, partial trim and unsafe Redis policy rejection. QG 4 through 7 have no new kernel, buffer, core codec or unsafe code. QG 8 and 9 passed documentation and consistency checks. Production qualification and collection remain in TODO.

## 2026-12-31 — Test plan for native Redis transactions

Exercise the generic and grouped WAL fixtures on a disposable primary with scripting explicitly denied. Repeat with opt-in Lua. Check predicate conflicts, a concurrent change between WATCH and EXEC, wrong-type and oversized append rejection before any write, transaction cancellation and reuse, and failure to enter MULTI. Retain the server interruption and recovery tests. These tests cover a single primary with stable policy and ACLs.

## 2026-12-31 — Quality gate for native Redis commands

Local checks passed. RedisKv now defaults to WATCH, predicate checks, MULTI, writes, EXEC and WAITAOF. Lua is an explicit choice. Both modes use native atomic reads. Claude reviewed the design and implementation in pane %71. Review prompted a successful startup probe, checking QUEUED acknowledgments and a deterministic test of concurrent changes between pipelines. See [six paired measurements](./LTM/swmr-object-storage.md#native-redis-commands-and-optional-lua).

QG 1 passed workspace Clippy, formatting, 1311 core tests, 35 storage integration tests, the Redis length boundary test, a doctest and 13 live Redis fixture runs. Both modes passed process loss and recovery. Native ran with scripting denied and takeover worked in both directions. QG 2 and 3 passed. Removing WATCH for mutation-only keys deliberately failed the controlled conflict test. Restoring it passed the full Redis gate. QG 4 through 7 have no new kernel, buffer, core codec or unsafe code. QG 8 and 9 passed docs and consistency checks. The single-primary operating limits and production follow-ups remain unchanged.

## 2026-12-31 — Test plan for single-Region MemoryDB durability

Exercise URL rejection and slot selection at the adapter boundary. A disposable cluster with CONFIG and WAITAOF forbidden must accept atomic binary transactions, reject stale predicates and preserve data on reopen. Check noeviction rejection and script failure. Keep standalone gates for accidental weakening of AOF checks. No generators needed for these protocol cases. Local tests cannot establish AWS durability or managed failover.

## 2026-12-31 — MemoryDB durability mode and protocol gate

Added the explicit [single-Region MemoryDB mode](./LTM/swmr-object-storage.md#single-region-amazon-memorydb). Kept standalone AOF requirements and the generic KV contract intact. Claude reviewed design, code, tests and docs in pane %71. The review caught a potential TLS initialization panic with multiple rustls providers. Respect the application provider and install ring if absent. The gate now requires one passing result per live fixture and exercises both providers together.

All 15 local Redis fixture runs passed, including verified TLS, noeviction rejection, discovery, reopening and atomic transactions without CONFIG or WAITAOF. A TLS slot lookup in the disposable cluster returned 6380, correcting an initial test expectation of the plaintext port 6379. Bazel repinning and lock verification passed. No live MemoryDB endpoint was supplied. AWS takeover and failover during writes remain unqualified.

## 2026-12-31 — MemoryDB writer test plan

Run the public constructor against a local TLS cluster with a private hosts file, check grouped acknowledgments across shards after reconnect, verify offload and recovery from a new workspace after checkpoint, and query the object-only publication. Interrupt a continuously writing client and check every acknowledged group and the all-or-none final uncertain group. Use integration fixtures because adapter unit tests cannot detect failures in writer recovery. Live AWS validation requires a dedicated cluster.

## 2026-12-31 — MemoryDB writer interruption gate

The [full MemoryDB writer fixture](./LTM/swmr-object-storage.md#single-region-amazon-memorydb) passed the public constructor, authenticated discovery, takeover, hard restart and graceful promotion through a demoted seed. Recovery rejected a missing committed segment with NotFound. Restoring the object and reopening with a higher term recovered every acknowledged group. A separate reader matched all 128 keys after another checkpoint and replay. Claude reviewed the design, harness and controls in pane %71.

All 20 local Redis fixtures passed in a clean gate run. The 1311 core tests, 39 storage tests including the doctest, workspace Clippy, formatting and consistency checks passed. The changes affect tests and documentation only. Local Redis uses AOF always. No AWS test endpoint was configured and sandbox SSO had expired. Live AWS durability and managed failover remain open.

## 2026-12-31 — Test plan for recovery object collection and the live object storage arm

Recover in all three WAL modes from only what a sweep kept, and delete each kept object in turn to show that it is needed. Pause a takeover exactly after the ownership check, where a wrong step order would delete live objects. Run marks concurrently with grouped commits and checkpoints. For the AWS arm, rehearse the exact runner script locally, since a script fault otherwise costs a provisioned stack. Include a refused failover and an expired write window as controls.

## 2026-12-31 — Recovery object collection and an object storage arm in the AWS gate

Claude took over as the implementer. `mark_wal` now collects retired native bases, direct segments and offloaded transactional tails. See the [safety argument](./LTM/swmr-object-storage.md#reclaiming-recovery-objects). Reversing its two steps, skipping the ownership check and omitting a base object each failed the new tests. Single-key KV streams still have no collector.

The AWS gate gained an [object arm](./LTM/swmr-object-storage.md#live-aws-arm) with MemoryDB, S3 and a forced failover during grouped writes. The interruption fixtures now take a time limit and a bounded reopen, because the earlier limit of 1,024 groups could end before a managed failover arrives. The release runner image was built and the exact runner script passed locally with a stub for the two AWS CLI calls. A refused failover and an expired write window both failed it. The first attempt at the second control failed for an unrelated reason, a container name shared by two parallel rehearsals, and was repeated alone.

Workspace Clippy, formatting, Terraform validation and the repository's Python consistency checks passed, as did 1311 core tests, 45 storage tests including the doctest, 12 default-feature tests, and all 20 live Redis fixtures. **No live AWS run has been made**, so MemoryDB durability, managed failover and real S3 remain unqualified.

The full `yesno-e2e` library tests then found that `scripts/gate-redis.sh` spelled out the scratch directory. The earlier runs had covered only the core and storage crates. It now sources `scripts/scratch.sh`, and all 108 tests and the Redis gate pass.

## 2026-12-31 — First live MemoryDB failover and S3 run

With the user's approval, the object arm ran alone in the sandbox account as `yn-object-1231051154` and passed. All 270 acknowledged groups survived a managed failover, and MemoryDB's event log confirmed the promotion. See the [measurements and limits](./LTM/swmr-object-storage.md#live-aws-arm). Terraform destroyed all 41 resources, and separate queries found no remaining cluster, bucket, instance, VPC, volume, file system, repository or role.

The run ended with a false warning that it was still standing. The exit trap in `gate-aws.sh` passed `YESNO_AWS_STATE_DIR` to `gate-aws-destroy.sh`, which treats that variable in any process as a live run, and so found itself. **The signal backstop had therefore refused every run**, and only the harness's own destroy worked. The trap now drops the variable. Checked against the finished run's empty state: refused before, accepted after, and still refused while another process holds the variable. An actual interrupted run was not tested.

## 2026-12-31 — Publication cost follows the change

A remote WAL writer now publishes only the chunks it changed, and the manifest is split into pages that readers reuse. With 128,000 chunks and one changed, a publication uploads 103 KiB instead of 23 MiB. See the [design, measurements and limits](./LTM/swmr-object-storage.md#incremental-publication). HEAD moved to format 2, and format 1 is refused. On a small database a refresh costs one more round trip than before.

The new tests compare published views with the engine's own snapshot after random changes, across failed, delayed and post-takeover publications. Seven planted bugs were used as controls. Three survived the first version of the tests: dropping the record before HEAD moved, not advancing the version of a replaced key, and skipping the page digest. The tests were strengthened and now catch all seven. An earlier control run was discarded because the unmodified code failed it too, through a wrong expected count.

`checkpoints.rs` read the old manifest JSON directly, so its helper now decodes the binary layout. One sweep there expects three candidates instead of two, because pages are separate objects.

## 2026-12-31 — Recovery images skip holes and reuse slabs

The user asked how the object backend treats punched holes. Shared checkpoints copy chunks and never see them, but WAL recovery images uploaded every slab in full, punched or not, and restoration allocated the zeros. Images now leave out trailing zeros and share unchanged slabs with the previous image. See the [rules, measurements and limits](./LTM/swmr-object-storage.md#recovery-image-reuse-and-holes). An idle checkpoint of a 112 MiB image now uploads 42 KiB.

Six planted bugs each failed the `wal_gc` tests: no presence check, no length check, no digest comparison, no trimming, no reuse, and a sweep that omits a slab. The new test first failed on its own wrong expected cardinality. A benchmark run after a failed build measured the old binary and was discarded, except as a repeat of the baseline.

## 2026-12-31 — Recovery images upload beside commits

GroupCommit now uploads a recovery image on a separate task while commits continue. See the [design, hazards and measurements](./LTM/swmr-object-storage.md#checkpoints-beside-commits). The longest commit during an incremental checkpoint of a 112 MiB image fell from about 750 ms to 200 ms. Two hazards shaped the design: a native checkpoint inside a commit would deadlock on the engine's backup lease, and `mark_wal` would have listed unfinished uploads as garbage.

New tests hold an upload halfway in all three WAL modes and then commit, publish, sweep, queue further checkpoints, shut down or take over. Eight planted bugs were used as controls. Releasing the files at the start of the upload survived at first, because the unit test never let the upload start. It now does, and all eight fail.

## 2026-12-31 — Second live run, with sustained S3 load

With the user's approval, the object arm ran again as `yn-object-1231073600` and passed. A new fixture commits, publishes, checkpoints, sweeps and reads at once for two minutes on S3, because the earlier ones used little data and never committed beside a checkpoint. See the [measurements and limits](./LTM/swmr-object-storage.md#second-run-with-sustained-load). The oldest commit in each refresh reached a verified read in 1.5 s at the median and 2.2 s at most. All 259 acknowledged groups survived the MemoryDB failover, but reopening took 87 s instead of 17 s, for an unknown reason. Terraform destroyed all 41 resources, and separate queries found nothing billable left.

## 2026-12-31 — Stale primaries during MemoryDB reopening

MemoryDB's event log shows that about 48 of the 87 seconds in the second live run came after the failover was reported complete. The adapter trusted the first node that answered, so an old primary naming itself could hold up every retry. It now asks the other nodes too, with shorter limits, and explains its failures. See the [evidence and limits](./LTM/swmr-object-storage.md#reopening-after-a-failover). Scripted nodes reproduce the defect, but nothing recorded in that run proves that it was the cause. No AWS resources were created for this.

## 2026-12-31 — Third live run did not reproduce the slow reopening

With the user's approval, the object arm ran as `yn-object-1231r3` and passed. All 214 acknowledged groups survived the failover, and the writer reopened after 17.5 s. The new trace shows an unreachable old primary rather than one that answers with stale data, so the suspected cause of the earlier 87 s is neither confirmed nor ruled out. See the [trace and its limits](./LTM/swmr-object-storage.md#reopening-after-a-failover). Terraform destroyed all 41 resources, and separate queries found nothing billable left.

## 2026-12-31 — Parallel search for a MemoryDB primary

Opening now probes named primaries and asks the other nodes at the same time, after the third live run showed tries waiting 5 s on an unreachable old primary. See [reopening after a failover](./LTM/swmr-object-storage.md#reopening-after-a-failover). Scripted nodes cover the pattern, and a serial variant fails two tests. Not run on AWS.

## 2026-12-31 — Retired single-key streams, full memory and disk, and a guide

- **Stream collection.** `mark_wal` now covers single-key KV writers. Segments moved from content-addressed names under a bucket-wide `wal/v1` to UUID names under the database prefix, and the commit root lists every stream that may have a record. `Kv` gained `delete`, with implementations for FileKv and ObjectKv. The stored layout of single-key streams changed; nothing was deployed. See [the argument](./LTM/swmr-object-storage.md#retired-single-key-streams). Four planted bugs were each caught.
- **A test changed its expectation.** `handoff_survives_both_sides_of_a_failed_transaction` required a second offload of equal bytes to hit the damaged first object. Fresh names make that impossible, so it now requires the opposite, and a new test with a damaging store covers the check after upload.
- **Redis faults.** The adapter needed no fix. The gate gained a full-memory fixture and a full-disk interruption in both write modes. See [what Redis does](./LTM/swmr-object-storage.md#full-memory-and-full-disk).
- **Documentation.** `docs/object-storage.md` is the new human guide. README, the docs index, integrations, operations and OVERVIEW refer to it.
- **Gates.** `scripts/gate-pg.sh` passed. `scripts/gate.sh` ran to the end with 3685 Rust tests passing and **one failed step, the Python client**. Its `.venv` predates the move of the checkout from `src/yesno` to `src/yesnodb`, so the `mypy` launcher names an interpreter that no longer exists. The client's own gate passed unchanged in a fresh environment through `UV_PROJECT_ENVIRONMENT`. The old `.venv` was left in place, so `gate.sh` keeps failing on this host until it is recreated. The Java client gate was skipped for lack of tools, and the MySQL, search, operator and filesystem gates and `--deep` were not run.
- **Gates, later the same day.** The user approved recreating the stale `.venv` from its lockfile, and `scripts/gate.sh` then passed in full. Only the Java client gate was skipped on this host.
