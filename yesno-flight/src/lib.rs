//! Arrow Flight for yesno **query results**, not for the WAL.
//!
//! The split is deliberate and the two services reached it from opposite ends.
//! WAL shipping is `yesno-server::replication` over plain tonic, because a log is an
//! opaque self-framed binary stream and wrapping it in Flight buys nothing. Here
//! the payload genuinely is columnar, so Flight is the right answer: a client
//! gets `RecordBatch`es over a standard protocol with no bespoke decoder.
//!
//! # Two things this server does that most Flight servers do not
//!
//! 1. **`FlightInfo.total_records` is exact.** For keys, ordinary Boolean
//!    expressions, and top-level view selection, the count comes from indexed
//!    container summaries without building the result. View folds and expansion
//!    remain eager transform boundaries and are counted after evaluation.
//! 2. **The ticket carries the snapshot version.** That is what makes a future
//!    multi-endpoint fetch *consistent* rather than merely parallel. See
//!    [`ticket`].
//!
//! # Flight SQL is cut, not deferred
//!
//! yesno is not SQL. Anyone wanting SQL over the wire runs DataFusion's
//! `FlightSqlService` on top of `yesno-datafusion`'s table provider, which is a
//! composition rather than a reimplementation. `do_exchange` is cut for the same
//! reason: there is no bidirectional use case that `do_get` plus `do_put` does
//! not already cover.
//!
//! # Page faults are bounded on the reactor
//!
//! A yesno read can take a major page fault on the mmap, parking a reactor
//! thread for 100 us to 10 ms. Until 2026-12-03 every read therefore went
//! through `spawn_blocking`, and that hop was most of a small read's cost:
//! about four thread switches, twice the server CPU of an inline read, and a
//! p90 of 95-240 us against 48 us. A `do_get` now **starts** a bare-key read
//! on the worker and lets it visit at most `INLINE_READ_CHUNKS` chunks there
//! (about 128 KiB of store). A read that has not finished by then, and every
//! expression read, continues on `spawn_blocking` onto a bounded channel,
//! which also supplies backpressure. The fault exposure on the reactor is that
//! bound, not zero. Everything else that reads or writes still goes through
//! `spawn_blocking` whole.

use std::sync::Arc;

#[cfg(feature = "server")]
use arrow_array::{BinaryArray, BooleanArray, RecordBatch, UInt64Array};
#[cfg(feature = "server")]
use arrow_flight::encode::FlightDataEncoderBuilder;
#[cfg(feature = "server")]
use arrow_flight::flight_service_server::FlightService;
#[cfg(feature = "server")]
use arrow_flight::{
    Action, ActionType, Criteria, Empty, FlightData, FlightDescriptor, FlightEndpoint, FlightInfo,
    HandshakeRequest, HandshakeResponse, PollInfo, PutResult, SchemaAsIpc, SchemaResult,
    Ticket as FlightTicket,
};
use arrow_schema::{DataType, Field, Schema, SchemaRef};
#[cfg(feature = "server")]
use futures::{stream::BoxStream, StreamExt, TryStreamExt};
#[cfg(feature = "server")]
use tonic::{Request, Response, Status, Streaming};
#[cfg(feature = "server")]
use yesno_core::{CodecError, Db};

/// The chunk source a windowed read walks, for one ticket.
///
/// **A bare key reads a prefix-restricted stream.** `key_stream_prefix_range` restricts both
/// the index cursor and the memtable iterator before the plan is collected and leaves
/// payloads lazy, so a narrow window of a large key costs the window and not the key -- a
/// 64-chunk window of a 1024-chunk key used to carry a 0.21-0.32 ms penalty for data the
/// client never asked for ( measured 2026-10-02 ). **An expression is materialized and
/// sought** instead, because its answer is computed and there is nothing on disk to window;
/// `seek` gallops, so that costs O( log delta ).
///
/// `from` is where to start, which is not always `t.prefix_lo`: the bitvector arm lends what
/// it can first and resumes here at the first prefix it could not lend.
///
/// **One function, because these two call sites drifted once already.** The borrow loop added
/// a day earlier ignored `t.expr` and answered a filtered ticket with the bare key -- a
/// silent superset, found by review rather than by a test -- precisely because it was a
/// second, parallel construction of this same choice. Keeping the choice in one place is what
/// stops a third copy repeating it.
#[cfg(feature = "server")]
fn windowed_source(
    snap: &yesno_core::Snapshot,
    t: &Ticket,
    from: yesno_core::Prefix48,
) -> std::result::Result<Window, Status> {
    match &t.expr {
        // **A bare-key expression is not a filter**, and materializing it is
        // pure loss: `Ticket::with_expr` inherits `whole_key`'s full window, so
        // the arm below reads exactly the same set by streaming it. The
        // descriptor arrives in this shape routinely rather than exotically --
        // `yesno-pg`'s `lower_all` returns `SetExpr::Key( k )` whenever no qual
        // lowered, which is every unfiltered scan of a foreign table -- so this
        // was the common case taking the expensive path.
        //
        // Found on 2026-10-09 while giving the plugin channel the same
        // normalization, which is the argument for having one evaluator behind
        // both transports: a cost asymmetry between them is a bug in exactly
        // the way a result asymmetry would be.
        //
        // The expression's own key, not `t.key`: when a ticket carries an
        // expression, the expression is the authority. `do_get` refuses a
        // ticket whose two keys disagree before it gets here, so this is the
        // same key either way, said in the place that would otherwise be wrong.
        Some(AnyExpr::Set(SetExpr::Key(k))) => Ok(Window::Key(
            snap.key_stream_prefix_range(*k, from, t.prefix_hi)
                .map_err(engine_status)?,
        )),
        Some(AnyExpr::Set(e)) => {
            let set = Arc::new(
                expr::lower(e, snap)
                    .and_then(|lowered| lowered.collect_set())
                    .map_err(engine_status)?,
            );
            let mut s = set.stream();
            yesno_core::stream::ChunkStream::seek(&mut s, from).map_err(engine_status)?;
            Ok(Window::Set(s))
        }
        // A bare key, or a sort already answered above.
        _ => Ok(Window::Key(
            snap.key_stream_prefix_range(t.key, from, t.prefix_hi)
                .map_err(engine_status)?,
        )),
    }
}

/// What [`windowed_source`] walks: a key's restricted stream, or a computed
/// set's.
///
/// **An enum, not a `BoxedStream`, because a read can change threads part way
/// through.** `do_get` starts a small read on the async worker and moves the
/// rest to the blocking pool ( see [`ReadBatches`] ), so the source has to be
/// `Send`, and `BoxedStream` is `Box<dyn ChunkStream>` without it. Both
/// variants are concrete types that are.
///
/// Every method of the trait is forwarded, the defaulted ones included: the
/// default `stats` and `cardinality_dyn` would quietly answer "no information"
/// and materialize, which is the trap `BoxedStream`'s own impl documents.
#[cfg(feature = "server")]
enum Window {
    Key(yesno_core::KeyStream),
    Set(yesno_core::stream::SetStream),
}

#[cfg(feature = "server")]
macro_rules! window_forward {
    ($self:ident, $s:ident => $e:expr) => {
        match $self {
            Window::Key($s) => $e,
            Window::Set($s) => $e,
        }
    };
}

#[cfg(feature = "server")]
impl yesno_core::ChunkStream for Window {
    fn next_chunk(
        &mut self,
    ) -> yesno_core::Result<Option<(yesno_core::Prefix48, yesno_core::Container)>> {
        window_forward!(self, s => s.next_chunk())
    }
    fn seek(&mut self, prefix: yesno_core::Prefix48) -> yesno_core::Result<()> {
        window_forward!(self, s => s.seek(prefix))
    }
    fn peek_prefix(&mut self) -> yesno_core::Result<Option<yesno_core::Prefix48>> {
        window_forward!(self, s => s.peek_prefix())
    }
    fn cardinality_hint(&self) -> (u64, Option<u64>) {
        window_forward!(self, s => s.cardinality_hint())
    }
    fn stats(&self) -> yesno_core::stream::StreamStats {
        window_forward!(self, s => s.stats())
    }
    fn next_cardinality(&mut self) -> yesno_core::Result<Option<(yesno_core::Prefix48, u64)>> {
        window_forward!(self, s => s.next_cardinality())
    }
    fn cardinality_dyn(&mut self) -> yesno_core::Result<u64> {
        window_forward!(self, s => s.cardinality_dyn())
    }
}

#[cfg(feature = "server")]
/// `Status::internal`, logged at ERROR: the server's own fault.
///
/// The RPC spans no longer log every failure at ERROR ( `err(level = "debug")`
/// on each ). They did, so a conditional write's routine "seat taken" -- an
/// expected `FAILED_PRECONDITION` under contention -- printed an ERROR line
/// each time: 12 912 in a one-minute load test on 2026-12-02. An operator
/// alerting on ERROR was paged for business as usual. Faults are therefore
/// logged where they are classified as faults, here and for overload in
/// [`engine_status`], and the caller's own errors stay at debug.
fn fault(message: impl Into<String>) -> Status {
    let status = Status::internal(message);
    tracing::error!(error = %status.message(), "request failed with a server fault");
    status
}

/// Map an engine error to a status a client can act on.
///
/// **`internal` is the wrong answer for a refusal.** A client that writes to a
/// read-only replica by mistake and is told "internal error" will retry, page
/// somebody, and look for a bug in the server — when what it needs to do is send
/// the write to the leader. `FailedPrecondition` is gRPC's "the system is not in
/// a state required for this operation", which is exactly the situation, and it
/// is the same code the leadership-term fence answers with for the same reason.
#[cfg(feature = "server")]
fn engine_status(e: CodecError) -> Status {
    match e {
        CodecError::ReadOnlyReplica => Status::failed_precondition(
            "this node is a read-only replica; send writes to its leader",
        ),
        // `failed_precondition`, and the gRPC spec's own gloss is the reason:
        // "the client should not retry until the system state has been
        // explicitly fixed". Fixing it here means asking for a new ticket. A
        // `unavailable` or `internal` would put the client in a retry loop
        // against a version that only recedes further.
        e @ CodecError::VersionReclaimed { .. } => Status::failed_precondition(format!(
            "{e}. This ticket was minted against a version the server has since \
             collapsed; call GetFlightInfo again."
        )),
        // Not the server's fault and not survivable by retrying: a version
        // this database never assigned. The likeliest cause is a ticket minted
        // against a *different* server — the case a fan-out coordinator creates
        // by construction — so name it rather than reporting a bare error.
        e @ CodecError::VersionNotVisible { .. } => Status::invalid_argument(format!(
            "{e}. A ticket is only valid against the server that minted it."
        )),
        // `aborted`, which gRPC glosses as a concurrency conflict the client
        // should retry at a higher level — and that is exactly right here: the
        // read was cut short to bound space amplification, and retrying at a
        // *newer* snapshot succeeds. The error carries the last key it reached
        // so the retry can resume rather than restart, so it is repeated in the
        // message: a status code cannot carry it and the client cannot
        // reconstruct it.
        e @ CodecError::SnapshotTooOld { .. } => Status::aborted(format!(
            "{e}. Retry at a fresh snapshot; a long scan can resume from the key named here."
        )),
        // Overload, and safe to retry after backing off: nothing was granted
        // and nothing was applied. `resource_exhausted`, as for this service's
        // own caps. Both were `Invariant`s and reached clients as `internal`
        // until 2026-11-30, so a client could only back off by matching the
        // message text.
        e @ (CodecError::ReaderRegistryFull { .. } | CodecError::CommitRingFull) => {
            tracing::warn!(error = %e, "request refused: the server is overloaded");
            Status::resource_exhausted(format!("{e}"))
        }
        // The peer's expression, not the engine: a division by zero pushed down
        // is the caller's error, as PostgreSQL's `division_by_zero` is. It was
        // an `Invariant` and so `internal` until 2026-12-02, which a
        // coordinator switching on the code could not tell from a corrupted
        // extent. Not retryable as sent.
        e @ CodecError::BadExpression(_) => Status::invalid_argument(format!("{e}")),
        // Every failed row, in the message and as a binary trailer a client
        // can read without parsing text. Nothing was applied, so the caller
        // can change the rows that failed and send the batch again.
        CodecError::PreconditionFailed { rows } => {
            let message = format!(
                "{} conditional row(s) did not hold, so nothing was applied: rows {rows:?}",
                rows.len()
            );
            let mut bytes = Vec::with_capacity(rows.len() * 4);
            for r in &rows {
                bytes.extend_from_slice(&r.to_le_bytes());
            }
            let mut metadata = tonic::metadata::MetadataMap::new();
            metadata.insert_bin(
                FAILED_ROWS_METADATA,
                tonic::metadata::MetadataValue::from_bytes(&bytes),
            );
            Status::with_metadata(tonic::Code::FailedPrecondition, message, metadata)
        }
        // Not retryable against this process: it refuses writes until an
        // operator restarts it, and `failed_precondition` says exactly that.
        e @ CodecError::WritesFenced { .. } => Status::failed_precondition(format!("{e}")),
        other => fault(format!("{other:?}")),
    }
}

pub mod client;
/// Executing a wire expression against a snapshot, re-exported from `yesno-eval`.
///
/// It was a module of this crate until 2026-10-09 and moved out so that
/// `yesno-plugin` -- whose `cdylib` C links -- can evaluate a pushed-down
/// filter without tonic and arrow coming with it. Re-exported under the name it
/// always had, so `yesno_flight::expr::lower` and every test that calls it are
/// unchanged.
#[cfg(feature = "server")]
pub use yesno_eval as expr;
pub mod ticket;

/// What a `FlightDescriptor` resolves to.
///
/// Named with a trailing digit to avoid colliding with `tonic::Request`, which
/// this module already imports.
#[cfg(feature = "server")]
enum Request2 {
    Key(u64),
    Expr(AnyExpr, Option<u64>),
}
pub use client::{failed_rows, Ack, ConditionalAck, QueryInfo, QueryStream, Taken, YesnoClient};
pub use ticket::{SetWire, Ticket};
pub use yesno_wire::{
    AnyExpr, BigBinOp, BigExpr, BigFoldOp, BigLit, BoolExpr, FoldOp, IntExpr, QueryRequest,
    SetExpr, Sort, VecBigExpr, VecIntExpr, VecSetExpr, ViewLayout, ViewSpec, MAX_WORK,
};

/// Space and reader counters returned by the `stats` Flight action.
///
/// This is the protobuf message defined by `proto/stats.proto`. Field numbers
/// are part of the public Flight wire contract and must never be reused.
#[derive(Clone, Copy, PartialEq, Eq, prost::Message)]
#[non_exhaustive]
pub struct ServerStats {
    #[prost(uint64, tag = "1")]
    pub allocated_bytes: u64,
    #[prost(uint64, tag = "2")]
    pub deferred_bytes: u64,
    #[prost(uint64, tag = "3")]
    pub wal_bytes: u64,
    #[prost(uint64, tag = "4")]
    pub live_readers: u64,
    #[prost(uint64, tag = "5")]
    pub shards: u64,
    /// Capability bits: see [`FEATURE_MIXED_PUT`].
    ///
    /// Tag 6, added after the first release. An older server does not send it
    /// and prost decodes the absence as zero, which is exactly the right
    /// answer: it supports none of the features the bits name.
    #[prost(uint64, tag = "6")]
    pub features: u64,
}

impl ServerStats {
    /// Decode a `ServerStats` protobuf action result.
    pub fn decode_protobuf(bytes: impl AsRef<[u8]>) -> Result<Self, prost::DecodeError> {
        prost::Message::decode(bytes.as_ref())
    }
}
/// S1: a stream of ordinals for one key.
pub fn ordinals_schema() -> SchemaRef {
    // No nulls, structurally: a posting list is a set of *present* values, and
    // absence is a closed-world fact already encoded by the ordinal's absence.
    Arc::new(Schema::new(vec![Field::new(
        "ordinal",
        DataType::UInt64,
        false,
    )]))
}

/// S4: one integer per constituent, in constituent order.
///
/// Row `i` is constituent `i`, which holds because the sort's contract is that
/// the vector is exactly the arity long **and** because the result is emitted
/// as a single batch. A chunked result would make the row index batch-local.
pub fn vec_int_schema() -> SchemaRef {
    Arc::new(Schema::new(vec![Field::new(
        "value",
        DataType::UInt64,
        false,
    )]))
}

/// S5: one arbitrary-precision integer, sign and canonical little-endian
/// magnitude. Exactly one row.
pub fn big_schema() -> SchemaRef {
    Arc::new(Schema::new(vec![
        Field::new("negative", DataType::Boolean, false),
        Field::new("magnitude", DataType::Binary, false),
    ]))
}

/// One row per value: sign and canonical little-endian magnitude.
///
/// Shared by the scalar and vector sorts, because a scalar answer *is* the
/// one-row case. Writing it once is what keeps the two from disagreeing about
/// column order or null-ness.
#[cfg(feature = "server")]
fn big_batch(values: &[yesno_core::bignum::BigInt]) -> RecordBatch {
    let signs: Vec<bool> = values.iter().map(|v| v.is_negative()).collect();
    let magnitudes: Vec<Vec<u8>> = values.iter().map(|v| v.magnitude().to_le_bytes()).collect();
    let borrowed: Vec<&[u8]> = magnitudes.iter().map(|m| m.as_slice()).collect();
    RecordBatch::try_new(
        big_schema(),
        vec![
            Arc::new(BooleanArray::from(signs)),
            Arc::new(BinaryArray::from(borrowed)),
        ],
    )
    .expect("two columns of the declared types")
}

/// The answer shape a ticket implies.
///
/// One place, consulted by **all three** sites that decide an answer's shape:
/// the `FlightInfo` `get_flight_info` advertises, the batches `do_get` builds,
/// and the schema its encoder stamps on the stream. Those three disagreeing is
/// what a client sees as a corrupt stream rather than an error -- and the
/// encoder was the one missed when this function was first written, which is
/// why the count is spelled out here.
#[cfg(feature = "server")]
fn schema_for(t: &Ticket) -> SchemaRef {
    // A set has a representation choice; the other sorts do not. A vector answers
    // one row per constituent and a scalar answers one row, and neither has a
    // container to ship, so `wire` is meaningless for them rather than merely
    // unused -- which is why it is matched only on the set arm.
    if matches!(&t.expr, None | Some(AnyExpr::Set(_))) {
        match t.wire {
            SetWire::Containers => return yesno_arrow::containers_schema(),
            // **One schema for the whole stream, carrying the origin of the whole
            // bitvector.** `bitvector_schema` puts the base ordinal in schema
            // metadata, and a Flight stream is stamped with exactly one schema, so a
            // per-chunk base could not be expressed here. It does not need to be:
            // the stream is dense and ordered, so row `n` across it is ordinal
            // `base + n` and batch boundaries carry no meaning.
            SetWire::Bitvector => {
                return yesno_arrow::bitvector_schema(
                    yesno_core::chunk_base(t.prefix_lo),
                    yesno_core::CHUNK_CARD,
                )
            }
            SetWire::Ordinals => {}
        }
    }
    match &t.expr {
        None | Some(AnyExpr::Set(_)) => ordinals_schema(),
        Some(AnyExpr::VecInt(_)) => vec_int_schema(),
        // The same two columns as a scalar, with one row per constituent. The
        // shape is identical, so the schema is the same function; the sort is
        // carried by the query, not by the columns.
        Some(AnyExpr::Big(_)) | Some(AnyExpr::VecBig(_)) => big_schema(),
    }
}

/// S2: `(key, ordinal)` pairs, the bulk-ingest and export shape.
pub fn pairs_schema() -> SchemaRef {
    Arc::new(Schema::new(vec![
        Field::new("key", DataType::UInt64, false),
        Field::new("ordinal", DataType::UInt64, false),
    ]))
}

/// S3: `( key, lo, hi, op )` for a mixed-operation ingest.
///
/// One row is one `WriteBatch` operation, and the operation set is the core's:
/// point insert and remove, **inclusive range** insert and remove, and whole-key
/// delete. `yesno-core`'s `WriteBatch` has always accepted all of these mixed
/// across arbitrary keys in one commit; only the wire could not say so.
///
/// # Why ranges are on the wire rather than expanded by the client
///
/// A range is one WAL record and one container call per chunk. Expanding it
/// into ordinals client-side discards both, which is the difference between
/// clearing a contiguous encoded row and writing 65 536 WAL operations to say
/// the same thing. A surface advertised as *the* remote atomic-batch API has to
/// carry the cheap form.
///
/// # Why three integer columns rather than two
///
/// `lo` and `hi` are the inclusive bounds for range operations. Point
/// operations set `hi == lo`, which is checked rather than ignored: a row with
/// `hi != lo` under [`OP_INSERT`] almost certainly meant a range, and silently
/// dropping `hi` would apply a fraction of what the caller asked for.
/// [`OP_DELETE_KEY`] names a whole key, so both bounds must be zero.
pub fn mutations_schema() -> SchemaRef {
    Arc::new(Schema::new(vec![
        Field::new("key", DataType::UInt64, false),
        Field::new("lo", DataType::UInt64, false),
        Field::new("hi", DataType::UInt64, false),
        Field::new("op", DataType::UInt8, false),
    ]))
}

/// Row operations for [`mutations_schema`].
///
/// Numbered explicitly and never reordered: these go on the wire.
pub const OP_INSERT: u8 = 0;
pub const OP_REMOVE: u8 = 1;
pub const OP_INSERT_RANGE: u8 = 2;
pub const OP_REMOVE_RANGE: u8 = 3;
pub const OP_DELETE_KEY: u8 = 4;
/// Insert one ordinal only if absent. A point row: `hi == lo`.
///
/// The three conditional operations make the whole batch conditional: if any
/// of their rows does not hold, nothing in the batch is applied and the call
/// fails `FAILED_PRECONDITION`, naming every failed row in the
/// [`FAILED_ROWS_METADATA`] trailer. See [`FEATURE_CONDITIONAL_APPLY`].
pub const OP_INSERT_IF_ABSENT: u8 = 5;
/// Remove one ordinal only if present. A point row: `hi == lo`.
pub const OP_REMOVE_IF_PRESENT: u8 = 6;
/// Insert the `count` lowest ordinals in `lo..=hi` absent from `key`, and the
/// same ordinals under `also` when that column is set. Needs the optional
/// `count` column, and reads the optional nullable `also` column; batches with
/// no such row may omit both. The chosen ordinals come back in the
/// acknowledgement after its sixteen bytes: per take row, its index (`u32`),
/// how many (`u32`), then the ordinals (`u64` each), all little-endian.
pub const OP_TAKE_FIRST_ABSENT: u8 = 7;

/// Binary trailer naming every failed conditional row: little-endian `u32`
/// row indices, ascending. Also listed in the status message.
pub const FAILED_ROWS_METADATA: &str = "yesno-failed-rows-bin";

/// `do_put` descriptor commands. **One is required.**
///
/// An absent or unrecognised command used to mean insert. That made every
/// future command a trap -- a client sending [`PUT_APPLY`] to a server that did
/// not know it would have had its *removals applied as insertions*, with no
/// error anywhere -- and it made the wire not self-describing: a stream's
/// meaning depended on what the server happened to recognise.
///
/// Both now fail. The two callers that relied on the default, the `yesno put`
/// CLI and the e2e harness, send [`PUT_INSERT`] explicitly instead; the Go and
/// C++ clients always did. Nothing is guessed, so no future command can be
/// mistaken for insert.
pub const PUT_INSERT: &[u8] = b"insert";
pub const PUT_REMOVE: &[u8] = b"remove";

/// Mixed inserts and removals, published as **one** commit.
///
/// Carries [`mutations_schema`]. Every record batch in the stream accumulates
/// into a single `WriteBatch` which commits once at end of stream, so the
/// returned version is the single instant at which every row became visible.
/// This is the difference from [`PUT_INSERT`], which commits per record batch
/// and can only report the last of several versions.
pub const PUT_APPLY: &[u8] = b"apply";

/// Prefix of a `do_put` command naming an open write transaction.
///
/// The full command is this prefix followed by the transaction's eight
/// little-endian bytes. Flight's `DoPut` carries a descriptor rather than a
/// `Ticket`, so the handle has to ride there; putting it in the command keeps
/// it on the *first* message, which is the only one the server inspects before
/// handing the stream to the decoder.
pub const PUT_TXN_PREFIX: &[u8] = b"txn:";

/// Point and key-level actions used by remote storage adapters.
///
/// Payloads are little-endian and fixed width: `clear` carries one key, while
/// the three point operations carry `(key, ordinal)`. Results are encoded as
/// one little-endian `u64`: the committed version for `clear`, and zero or one
/// for the point operations.
pub const ACTION_CLEAR: &str = "clear";
pub const ACTION_CONTAINS: &str = "contains";
pub const ACTION_INSERT_ONE: &str = "insert_one";
pub const ACTION_REMOVE_ONE: &str = "remove_one";

/// Write-transaction actions.
///
/// `begin` returns eight little-endian bytes naming the transaction. `commit`
/// and `abort` take those bytes back; `commit` returns the version every
/// staged row became visible at.
///
/// **`commit` is idempotent within one live service, and only there.** A
/// committed transaction's outcome is remembered for [`COMMIT_MEMORY`]
/// entries, so a *prompt* retry after a lost response returns the original
/// version instead of failing or committing twice.
///
/// That memory is in process memory and bounded. A restart loses every
/// outcome, and later traffic evicts older ones. So this covers a retry
/// against the same running server before eviction, and **not** the case a
/// change-data pipe actually has to survive: losing the response and then
/// finding the server restarted. Such a caller cannot recover the version its
/// transaction committed at, and must not assume replaying under the old
/// handle is safe -- handles do not recur, so the replay fails closed rather
/// than resolving something else, but the original outcome is simply gone.
///
/// Durable idempotency needs a client-supplied identity derived from the
/// source transaction, persisted with the commit, or an equivalent durable
/// outcome query. Neither exists; see `durable-write-transaction-idempotency`
/// in `TODO.md`.
///
/// **What an exclusive writer can do instead**, stated because it is a weaker
/// contract and should not be mistaken for the one above: these operations are
/// replay-idempotent -- inserting a present ordinal or removing an absent one
/// changes nothing -- so replaying a whole source transaction after a
/// `NotFound` converges on the same final set. That recovers *state*, not
/// *identity*: it may publish a second version for one source transaction, and
/// readers may observe the committed state at a version for which the pipe
/// never recorded a source-position mapping. There is no partial application
/// at any point, because the original commit and the replay are each atomic --
/// the exposure is an unrecorded mapping, not a torn state. Sound only for a
/// single writer whose source transactions are replayable in full.
pub const ACTION_BEGIN_WRITE: &str = "begin_write";
pub const ACTION_COMMIT_WRITE: &str = "commit_write";
pub const ACTION_ABORT_WRITE: &str = "abort_write";

/// Capability bits reported by [`ServerStats::features`].
///
/// A server that predates the field reports zero, because protobuf decodes an
/// absent field as its default. **A client must check before sending a new
/// `do_put` command**: an older server treats an unknown command as insert,
/// which turns a mixed batch's removals into insertions with no error
/// anywhere.
pub const FEATURE_MIXED_PUT: u64 = 1 << 0;
pub const FEATURE_WRITE_TRANSACTIONS: u64 = 1 << 1;
/// `apply` and a write transaction accept [`yesno_arrow::containers_schema`] batches.
pub const FEATURE_CONTAINER_PUT: u64 = 1 << 2;
/// The conditional mutation operations: [`OP_INSERT_IF_ABSENT`],
/// [`OP_REMOVE_IF_PRESENT`] and [`OP_TAKE_FIRST_ABSENT`]. A server without it
/// refuses those operation codes as `INVALID_ARGUMENT`, so it cannot misapply
/// them, but a client should still ask before relying on them.
pub const FEATURE_CONDITIONAL_APPLY: u64 = 1 << 3;

/// Everything this build implements.
pub const FEATURES: u64 = FEATURE_MIXED_PUT
    | FEATURE_WRITE_TRANSACTIONS
    | FEATURE_CONTAINER_PUT
    | FEATURE_CONDITIONAL_APPLY;

/// Live write transactions a server will hold at once.
pub const MAX_OPEN_TRANSACTIONS: usize = 256;

/// Rows a single write transaction may stage.
///
/// Staged work is held in memory until commit, so this is a real bound rather
/// than a formality. Exceeding it fails the `do_put` that crossed it and
/// leaves the transaction open to be aborted: silently splitting into two
/// commits would break the one guarantee the caller asked for.
pub const MAX_TRANSACTION_ROWS: u64 = 16 * 1024 * 1024;

/// Container payload bytes a single write transaction may stage.
///
/// **A second bound is needed because a container row is not a row-sized thing.**
/// [`MAX_TRANSACTION_ROWS`] bounds staged memory only while a row costs a few dozen bytes;
/// a bitmap container costs 8 KiB, so 16 Mi of them would be 128 GiB of staged payload and
/// the row bound would permit it. Rows are still counted -- a container row counts the
/// ordinals it carries, so the two wires report the same figure for the same write -- and
/// this bounds the bytes behind them.
///
/// Sized for the case this exists for: a dense page of 1024 bitmap chunks is 8 MiB, so 256
/// MiB holds a bundle of thirty-two such pages in one atomic commit. Exceeding it fails the
/// `do_put` that crossed it and leaves the transaction open to be aborted, exactly as the row
/// bound does, because silently splitting into two commits would break the one guarantee the
/// caller asked for.
pub const MAX_TRANSACTION_CONTAINER_BYTES: u64 = 256 * 1024 * 1024;

/// Committed transaction outcomes remembered for idempotent retry.
///
/// In memory, bounded, and lost on restart. This is the whole extent of the
/// idempotency guarantee; see [`ACTION_COMMIT_WRITE`] for what that does and
/// does not cover.
pub const COMMIT_MEMORY: usize = 1024;

/// Rows per `RecordBatch`. 64 KiB of `u64`, which fits L2 and matches
/// DataFusion's default `batch_size`.
const BATCH_ROWS: usize = 8192;

/// The widest prefix window a materialized bitvector may span.
///
/// A bitvector costs a fixed amount per ordinal *position*, so its size is a function of
/// the window and not of the cardinality -- 8 KiB of payload per chunk whether the chunk
/// holds one ordinal or 65 535. At this cap that is 128 MiB of payload covering `2^30`
/// positions: a large answer and a finite one, where the `2^48` chunks a default whole-key
/// ticket names would be two pebibytes.
///
/// **On the wire it is about twice the payload, measured 2026-10-01.** arrow-rs writes an
/// all-valid validity buffer for a boolean column even when the field is declared
/// non-nullable -- 65 536 rows produce a 16 712-byte stream for 8 192 bytes of payload,
/// ratio 2.04, identical whether the field is nullable or not. So this cap admits roughly
/// 256 MiB of stream, and the representation's honest advantage over an ordinal is **32x**
/// rather than the 64x the payload alone suggests. The cap was chosen against the payload
/// figure; it is not halved, because what it exists to refuse is an unbounded *window*
/// rather than a large answer.
///
/// So this is a **refusal**, not a truncation: answering a narrower window than was
/// asked for would be a silently wrong answer, and the caller cannot tell a clipped
/// bitvector from a sparse one.
const BITVECTOR_MAX_CHUNKS: u64 = 16_384;

/// Chunks per batch on the bitvector arm.
///
/// 64 chunks is 512 KiB of bits, chosen inside a **measured plateau** rather than at a
/// guessed optimum. Serializing 128 MiB through the IPC stream writer at varying batch
/// sizes ( 2026-10-01 ): 8 KiB batches run at 22-24 GiB/s, 64 KiB at 76-79, 2 MiB at
/// 60-103, 16 MiB at 50-70, and a single 128 MiB batch collapses to **1.9 GiB/s**. So
/// anything from 64 KiB to 2 MiB is indistinguishable within run-to-run variance, one chunk
/// per batch is three times worse, and a very large batch is catastrophic -- the writer
/// stages each batch through a copy, which is cheap only while it fits cache.
const BITVECTOR_CHUNKS_PER_BATCH: usize = 64;

/// Containers per batch on the dense arm.
///
/// Deliberately far smaller than [`BATCH_ROWS`], because a row here is a whole
/// container rather than one ordinal: at `BATCH_ROWS` rows a batch of dense bitmaps
/// would be hundreds of megabytes. 512 bitmap containers is about 4 MiB, which is
/// the same order as `BATCH_ROWS` ordinals.
const CONTAINER_BATCH_ROWS: usize = 512;

#[cfg(feature = "server")]
#[derive(Clone)]
pub struct YesnoFlightService {
    db: Arc<Db>,
    /// Snapshots held open between `GetFlightInfo` and `DoGet`, by version.
    ///
    /// **A ticket names a version and nothing held it open.** A checkpoint
    /// between the two calls moved the reclamation floor past it and `DoGet`
    /// refused — correctly, rather than answering from a different instant, but
    /// a coordinator fanning one query across endpoints then had to re-mint.
    ///
    /// `Snapshot` clones by **refcounting its registry slot**, so a clone
    /// parked here pins the version for exactly as long as it lives. A lease is
    /// therefore a registered reader with a deadline, and needs no new
    /// retention mechanism.
    leases: LeaseMap,
    lease_ttl: std::time::Duration,
    /// At most this many leases at once: half of `max_readers`, so leases
    /// alone can never take the slots every other reader of the same database
    /// needs (`DoGet` itself, the plugin channel, replication). The oldest
    /// lease goes first.
    lease_cap: usize,
    /// How long `GetFlightInfo` will wait for a requested version to become
    /// readable before refusing.
    ///
    /// This existed because `commit` returned a version that was not
    /// necessarily visible yet, and a client that read back its own write hit
    /// that as an intermittent `VersionNotVisible`. Since 2026-12-01 `commit`
    /// waits for `visible`, so a version this server's own commit returned is
    /// readable at once. The wait still serves a version from somewhere else:
    /// a follower behind its leader, or a coordinator's ticket from another
    /// endpoint.
    ///
    /// Deliberately short. The window it closes is **one fsync**; a gap
    /// larger than that is replication lag or a version this database never
    /// assigned, and neither should be hidden behind a server-side block that
    /// holds a `spawn_blocking` thread.
    ///
    /// **A ticket minted by a different leader now costs this wait before it
    /// is rejected**, where it used to be refused instantly — that case is
    /// indistinguishable here from a version about to arrive, which is the whole
    /// reason the wait is bounded and short. A *reclaimed* version is not
    /// affected: it sits **below** the watermark, so the wait returns at once and
    /// `snapshot_at` reports `VersionReclaimed` with no added latency.
    visibility_wait: std::time::Duration,
    /// Open write transactions and the outcomes of recently committed ones.
    writes: Arc<std::sync::Mutex<WriteTransactions>>,
    /// Calls this service has answered, by kind.
    ///
    /// Shared and cheap to read; see [`RequestCounts`].
    requests: Arc<RequestCounts>,
    /// How long an untouched write transaction survives.
    ///
    /// Staged work is memory the client is holding on the server, so an
    /// abandoned transaction has to be reclaimable without the client. It is a
    /// *deadline* rather than a lease renewed by use: a transaction that keeps
    /// streaming still expires, which bounds the worst case at one deadline's
    /// worth of memory per open transaction rather than an unbounded one.
    write_ttl: std::time::Duration,
}

/// Calls a service has answered, by kind.
///
/// # Why a counter exists at all
///
/// The aggregate pushdown's whole claim is that a `count(*)` is **one
/// `get_flight_info` and no `do_get`** -- the count comes from container
/// popcounts in the index, so no ordinal is read, transferred or decoded. That
/// is a statement about *how many requests a query makes*, and until 2026-10-10
/// nothing anywhere could see it: `yesno-pg`'s fixtures assert the numbers a
/// query returns and `ServerStats` reports space and readers. A regression that
/// doubled the requests went in undetected and its repair came out unverified,
/// both on that same property.
///
/// Counted here rather than reported through the `stats` action, because the
/// consumer is a test harness holding the service in-process. Putting it on the
/// wire is a separate want with a separate audience, and this needs no protobuf
/// field to be useful to the gate.
///
/// `Relaxed` throughout: these are diagnostics, nothing branches on them, and a
/// reader that observes one increment late has still observed a count it can
/// compare against another reading taken the same way.
#[derive(Default, Debug)]
pub struct RequestCounts {
    pub flight_infos: std::sync::atomic::AtomicU64,
    pub do_gets: std::sync::atomic::AtomicU64,
    pub do_puts: std::sync::atomic::AtomicU64,
}

impl RequestCounts {
    /// `( flight_infos, do_gets, do_puts )` as of now.
    pub fn read(&self) -> (u64, u64, u64) {
        use std::sync::atomic::Ordering::Relaxed;
        (
            self.flight_infos.load(Relaxed),
            self.do_gets.load(Relaxed),
            self.do_puts.load(Relaxed),
        )
    }
}

#[cfg(feature = "server")]
struct TicketLease {
    snap: yesno_core::Snapshot,
    expires: std::time::Instant,
}

#[cfg(feature = "server")]
type LeaseMap = Arc<std::sync::Mutex<std::collections::HashMap<u64, TicketLease>>>;

/// Release leases to free a reader slot: every expired one, or failing that the
/// oldest live one. Returns whether any lease was released.
///
/// Releasing a live lease costs nothing that matters: a `DoGet` that finds no
/// lease re-opens its version with `snapshot_at`, which answers unless a
/// checkpoint has reclaimed the version since. A full registry costs every read.
///
/// The released snapshots are dropped after the lock is let go, since
/// releasing a slot may touch the shared reader registry.
#[cfg(feature = "server")]
fn release_leases(leases: &LeaseMap) -> bool {
    let released: Vec<TicketLease> = {
        let mut map = leases.lock().unwrap_or_else(|e| e.into_inner());
        let now = std::time::Instant::now();
        let mut victims: Vec<u64> = map
            .iter()
            .filter(|(_, lease)| lease.expires <= now)
            .map(|(version, _)| *version)
            .collect();
        if victims.is_empty() {
            victims.extend(
                map.iter()
                    .min_by_key(|(_, lease)| lease.expires)
                    .map(|(version, _)| *version),
            );
        }
        victims
            .into_iter()
            .filter_map(|version| map.remove(&version))
            .collect()
    };
    !released.is_empty()
}

/// Open a snapshot, releasing ticket leases while the reader registry is full.
///
/// **Every snapshot this service takes goes through here**, and that is the
/// fix for a wedge an external load test found on 2026-11-30. Leases were
/// swept only inside [`YesnoFlightService::hold`], which runs after a snapshot
/// has been granted. Once leases filled the registry no snapshot was granted,
/// so nothing swept, and every read failed until restart, including reads
/// that take no lease. A refusal now releases leases and retries. It gives up
/// only when no lease is left to release, and then the slots belong to readers
/// this service cannot release, and `resource_exhausted` is the truth.
#[cfg(feature = "server")]
fn open_with_room<T>(
    leases: &LeaseMap,
    mut open: impl FnMut() -> std::result::Result<T, CodecError>,
) -> std::result::Result<T, CodecError> {
    loop {
        match open() {
            Err(e @ CodecError::ReaderRegistryFull { .. }) => {
                if !release_leases(leases) {
                    return Err(e);
                }
            }
            other => return other,
        }
    }
}

#[cfg(feature = "server")]
/// What a `do_put` stream is doing, decided from the first descriptor.
#[cfg(feature = "server")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PutMode {
    Insert,
    Remove,
    Apply,
    Txn(u64),
}

#[cfg(feature = "server")]
impl PutMode {
    fn name(self) -> &'static str {
        match self {
            PutMode::Insert => "insert",
            PutMode::Remove => "remove",
            PutMode::Apply => "apply",
            PutMode::Txn(_) => "transaction",
        }
    }
}

/// Decide the mode. Every stream must name one.
///
/// Absent, empty and unrecognised are all errors. Nothing here guesses, which
/// is what stops a command this server does not know from being applied as
/// some other operation the caller did not ask for.
#[cfg(feature = "server")]
fn put_mode(cmd: Option<&[u8]>) -> Result<PutMode, Status> {
    match cmd {
        None | Some([]) => Err(Status::invalid_argument(
            "do_put needs a descriptor command: insert, remove, apply, or a transaction \
             handle. It used to default to insert, which meant a command this server did \
             not recognise silently inserted rows a client meant to remove",
        )),
        Some(c) if c == PUT_INSERT => Ok(PutMode::Insert),
        Some(c) if c == PUT_REMOVE => Ok(PutMode::Remove),
        Some(c) if c == PUT_APPLY => Ok(PutMode::Apply),
        Some(c) if c.starts_with(PUT_TXN_PREFIX) => {
            let rest = &c[PUT_TXN_PREFIX.len()..];
            let bytes: [u8; 8] = rest.try_into().map_err(|_| {
                Status::invalid_argument(
                    "a transaction do_put command is the prefix plus eight little-endian bytes",
                )
            })?;
            Ok(PutMode::Txn(u64::from_le_bytes(bytes)))
        }
        Some(other) => Err(Status::invalid_argument(format!(
            "unknown do_put command {:?}; this server understands insert, remove, apply \
             and a transaction handle. Check ServerStats::features before sending a \
             command an older server would silently treat as insert",
            String::from_utf8_lossy(other)
        ))),
    }
}

/// The `( key, ordinal )` columns of [`pairs_schema`].
#[cfg(feature = "server")]
fn pair_columns(b: &RecordBatch) -> Result<(&UInt64Array, &UInt64Array), Status> {
    let keys = b
        .column_by_name("key")
        .and_then(|c| c.as_any().downcast_ref::<UInt64Array>())
        .ok_or_else(|| Status::invalid_argument("expected a UInt64 `key` column"))?;
    let ords = b
        .column_by_name("ordinal")
        .and_then(|c| c.as_any().downcast_ref::<UInt64Array>())
        .ok_or_else(|| Status::invalid_argument("expected a UInt64 `ordinal` column"))?;
    Ok((keys, ords))
}

/// Record a homogeneous batch, returning the rows staged.
#[cfg(feature = "server")]
fn stage_pairs(
    wb: &mut yesno_core::WriteBatch,
    b: &RecordBatch,
    remove: bool,
) -> Result<u64, Status> {
    let (keys, ords) = pair_columns(b)?;
    for i in 0..b.num_rows() {
        if remove {
            wb.remove(keys.value(i), ords.value(i));
        } else {
            wb.insert(keys.value(i), ords.value(i));
        }
    }
    Ok(b.num_rows() as u64)
}

/// Record a mixed batch carrying [`mutations_schema`].
///
/// **Rows are recorded in arrival order and never grouped by kind.** That is
/// the whole correctness argument for mixing: `WriteBatch` sorts by key through
/// a `( key, arrival index )` pair, so operations on one key keep the order
/// they were recorded in. `delete_key` followed by inserts therefore means
/// replacement, and `remove` followed by `insert` of the same membership means
/// present. Regrouping by operation would still look atomic and would silently
/// invert both.
///
/// An unrecognised `op` is rejected rather than defaulted, for the reason
/// [`put_mode`] gives one level up -- and here it would be worse, because a
/// per-row default turns *part* of a batch into the wrong operation, which is
/// harder to notice than a whole stream going the wrong way.
#[cfg(feature = "server")]
/// One validated row, ready to apply and unable to fail.
///
/// Decoding is separated from application so that a batch is **all or
/// nothing**. It used to apply row by row as it validated, so an invalid row
/// left every earlier row of the same batch already in the resident
/// `WriteBatch` -- the staging call reported failure and the transaction could
/// still be committed with the partial work. A caller was told its write did
/// not happen and could then publish it.
#[cfg(feature = "server")]
enum Staged {
    Insert(u64, u64),
    Remove(u64, u64),
    InsertRange(u64, u64, u64),
    RemoveRange(u64, u64, u64),
    DeleteKey(u64),
    /// One chunk's worth of ordinals, unioned into whatever is there.
    ///
    /// **Boxed, and that is not a style choice.** `yesno_core::db::Op::PatchChunk` held two
    /// containers inline, which took `Op` from 72 to 128 bytes and cost a measured 1.763 s
    /// to 2.471 s on an isolated point-ingest benchmark -- a 40% regression on a path that
    /// never patches a chunk, because every variant pays for the widest one. `patch_chunk`'s
    /// own documentation records that it then happened a second time in a downstream
    /// consumer that mirrored the interface into its own batch enum. This enum is that same
    /// shape, so it takes the same precaution.
    PatchChunk(u64, yesno_core::Prefix48, Box<yesno_core::Container>),
    InsertIfAbsent(u64, u64),
    RemoveIfPresent(u64, u64),
    /// Boxed for the reason `PatchChunk` is: every variant pays for the widest.
    TakeFirstAbsent(Box<TakeRow>),
}

/// An [`OP_TAKE_FIRST_ABSENT`] row.
#[cfg(feature = "server")]
#[derive(Debug)]
struct TakeRow {
    key: u64,
    lo: u64,
    hi: u64,
    n: u32,
    also: Option<u64>,
}

#[cfg(feature = "server")]
fn apply_staged(wb: &mut yesno_core::WriteBatch, ops: Vec<Staged>) {
    for op in ops {
        match op {
            Staged::Insert(key, ordinal) => {
                wb.insert(key, ordinal);
            }
            Staged::Remove(key, ordinal) => {
                wb.remove(key, ordinal);
            }
            Staged::InsertRange(key, lo, hi) => {
                wb.insert_range(key, lo, hi);
            }
            Staged::RemoveRange(key, lo, hi) => {
                wb.remove_range(key, lo, hi);
            }
            Staged::DeleteKey(key) => {
                wb.delete_key(key);
            }
            Staged::InsertIfAbsent(key, ordinal) => {
                wb.insert_if_absent(key, ordinal);
            }
            Staged::RemoveIfPresent(key, ordinal) => {
                wb.remove_if_present(key, ordinal);
            }
            Staged::TakeFirstAbsent(t) => {
                wb.take_first_absent(t.key, t.lo, t.hi, t.n, t.also);
            }
            Staged::PatchChunk(key, prefix, c) => {
                // `patch_chunk` computes `( old \ clear ) union set`, so an empty `clear`
                // makes this a union -- the same meaning `insert` has, which is what lets a
                // container batch and a pair batch of the same set be interchangeable.
                wb.patch_chunk(key, prefix, &EMPTY_CONTAINER, &c);
            }
        }
    }
}

/// The `clear` half of an additive patch.
///
/// Built once rather than per row: `patch_chunk` takes it by reference and does not keep it.
#[cfg(feature = "server")]
static EMPTY_CONTAINER: std::sync::LazyLock<yesno_core::Container> =
    std::sync::LazyLock::new(yesno_core::Container::new_array);

/// Decode a batch for `apply` or a write transaction, from whichever declared schema it
/// carries.
///
/// # Why this dispatches on the schema and [`put_mode`] refuses to guess
///
/// Those look like the same decision and are not. `put_mode` rejects an absent or unknown
/// *command* because a command names the **operation**, and defaulting one silently turned a
/// mixed batch's removals into insertions. Here the operation is already named -- the caller
/// said `apply` -- and what varies is only the **encoding** of the rows. Arrow IPC carries
/// the schema with the data, so the batch states its own encoding; nothing is inferred from
/// what the server happens to recognise, and a batch matching neither schema is an error
/// rather than a default.
///
/// # Why a container batch is worth a second encoding at all
///
/// The pair and mutation wires cost one row per **set bit**. Measured on a 64-chunk
/// half-dense page -- 2 097 152 set bits over 512 KiB of actual bitmap -- the pair wire is
/// 34 126 004 bytes, 16.3 bytes per bit and 65x the data it carries, and `do_put` took
/// 1012.8 ms to move it. The same set as container payloads is 526 948 bytes, 0.251 bytes
/// per bit and 1.005x the raw bitmap: **64.8x less wire** ( measured 2026-10-03 ). The
/// 8 MiB page this exists for would be ~546 MB of pairs against ~8.4 MB of containers.
///
/// It costs no new encoder and no new schema. The payload column is the container's
/// Roaring-spec bytes, byte-identical to what the page store holds, to what a `.roaring`
/// file holds, and to what [`yesno_arrow::containers_schema`] already ships on the **read**
/// side -- so this is the write half of a wire that was already round-trip tested.
///
/// # Insert only, deliberately
///
/// A container row unions into whatever is there. There is no removal form because
/// `containers_schema` has no `op` column, and giving it one would fork it from the read
/// side's schema, which is the single property that makes this cheap. A dense removal is
/// `remove_range` on the mutation wire and costs one row; a scattered one is the pair wire's
/// case. Mixing both encodings in one `apply` stream is allowed and ordered, so a caller
/// needing both sends both kinds of batch.
#[cfg(feature = "server")]
fn decode_put_batch(b: &RecordBatch) -> Result<(Vec<Staged>, u64), Status> {
    if b.schema() == yesno_arrow::containers_schema() {
        return decode_containers(b);
    }
    Ok((decode_mutations(b)?, 0))
}

/// Decode a [`yesno_arrow::containers_schema`] batch into additive chunk patches.
///
/// **Decoded in full before anything is applied**, which is the same all-or-nothing
/// discipline [`Staged`] exists for -- and it is free here, because `read_containers`
/// already returns a vector. It also validates: every payload goes through
/// `codec::decode`, which is a fuzz target by contract and must return `Err` or a container
/// satisfying its invariants for **any** input, never panic. So a malformed payload from an
/// untrusted client is an `invalid_argument`, not a crash, and that property is inherited
/// rather than re-implemented here.
#[cfg(feature = "server")]
fn decode_containers(b: &RecordBatch) -> Result<(Vec<Staged>, u64), Status> {
    let rows = yesno_arrow::read_containers(b).map_err(|e| {
        Status::invalid_argument(format!("containers batch could not be decoded: {e}"))
    })?;
    // **The payload bytes as they arrived**, read off the column rather than re-derived from
    // the decoded containers. Re-deriving would need a byte-length function in
    // `yesno-core`'s codec, which has no other caller and would therefore be public API
    // carried for one accounting line -- and it would answer a slightly different question,
    // since a decoded container may re-encode to a different length than it was sent as.
    // What the bound cares about is what the server was asked to hold.
    //
    // The downcast cannot fail: `read_containers` above has already established the schema.
    let bytes = b
        .column(4)
        .as_any()
        .downcast_ref::<BinaryArray>()
        .map(|p| p.value_data().len() as u64)
        .unwrap_or(0);
    Ok((
        rows.into_iter()
            .map(|(key, prefix, c)| Staged::PatchChunk(key, prefix, Box::new(c)))
            .collect(),
        bytes,
    ))
}

/// Ordinals a staged batch writes, for **reporting**.
///
/// A container row reports the ordinals it holds rather than one row, so the same logical
/// write reports the same figure whichever wire carried it -- a client comparing the two
/// encodings is told it wrote the same thing, because it did. The client's
/// `apply_containers` sums the same column, so the acknowledgement check compares the
/// cardinality encoded against the cardinality decoded.
///
/// **This is not what the bounds count, and conflating the two was a real defect.** Counted
/// against [`MAX_TRANSACTION_ROWS`], an 8 MiB page -- 1024 bitmap chunks, 33 554 432
/// ordinals -- was refused with "apply exceeded 16777216 staged rows", which is precisely
/// the case the dense wire exists to make possible. A 64-chunk page passed and hid it; only
/// measuring at the size the backlog actually names surfaced it.
#[cfg(feature = "server")]
fn staged_rows(ops: &[Staged]) -> u64 {
    ops.iter()
        .map(|op| match op {
            Staged::PatchChunk(_, _, c) => c.len() as u64,
            _ => 1,
        })
        .sum()
}

/// Staged operations, for the **memory bound**.
///
/// [`MAX_TRANSACTION_ROWS`] exists to bound what the server holds until commit, and what it
/// holds is one `Staged` per row of the batch -- so that is what gets counted, whatever a
/// row happens to mean. For a container row the payload behind it is bounded separately by
/// [`MAX_TRANSACTION_CONTAINER_BYTES`], because one chunk is 8 KiB whether it carries one
/// ordinal or 65 536 and an operation count cannot see that.
///
/// Three quantities, deliberately not two: what the caller wrote ( ordinals ), how many
/// operations hold it, and how many payload bytes those operations point at. Any one of them
/// standing in for another lets a bound reject work it was not meant to reject, or admit
/// memory it was meant to refuse.
#[cfg(feature = "server")]
fn staged_ops(ops: &[Staged]) -> u64 {
    ops.len() as u64
}

#[cfg(feature = "server")]
fn decode_mutations(b: &RecordBatch) -> Result<Vec<Staged>, Status> {
    let col = |name: &str| -> Result<&UInt64Array, Status> {
        b.column_by_name(name)
            .and_then(|c| c.as_any().downcast_ref::<UInt64Array>())
            .ok_or_else(|| {
                Status::invalid_argument(format!(
                    "expected a UInt64 `{name}` column; a mixed batch uses mutations_schema()"
                ))
            })
    };
    let keys = col("key")?;
    let los = col("lo")?;
    let his = col("hi")?;
    let ops = b
        .column_by_name("op")
        .and_then(|c| c.as_any().downcast_ref::<arrow_array::UInt8Array>())
        .ok_or_else(|| {
            Status::invalid_argument(
                "expected a UInt8 `op` column; a mixed batch uses mutations_schema()",
            )
        })?;

    // Present only in a batch that carries an `OP_TAKE_FIRST_ABSENT` row.
    let counts = b
        .column_by_name("count")
        .map(|c| {
            c.as_any()
                .downcast_ref::<UInt64Array>()
                .ok_or_else(|| Status::invalid_argument("a `count` column must be UInt64"))
        })
        .transpose()?;
    let alsos = b
        .column_by_name("also")
        .map(|c| {
            c.as_any()
                .downcast_ref::<UInt64Array>()
                .ok_or_else(|| Status::invalid_argument("an `also` column must be UInt64"))
        })
        .transpose()?;

    let mut staged = Vec::with_capacity(b.num_rows());
    for i in 0..b.num_rows() {
        let (key, lo, hi) = (keys.value(i), los.value(i), his.value(i));
        let point = |what: &str| -> Result<(), Status> {
            if hi == lo {
                Ok(())
            } else {
                Err(Status::invalid_argument(format!(
                    "row {i} is a point {what} with lo {lo} and hi {hi}; set hi == lo, \
                     or use the range operation if a range was meant"
                )))
            }
        };
        staged.push(match ops.value(i) {
            OP_INSERT => {
                point("insert")?;
                Staged::Insert(key, lo)
            }
            OP_REMOVE => {
                point("remove")?;
                Staged::Remove(key, lo)
            }
            OP_INSERT_RANGE => {
                range_bounds(i, lo, hi)?;
                Staged::InsertRange(key, lo, hi)
            }
            OP_REMOVE_RANGE => {
                range_bounds(i, lo, hi)?;
                Staged::RemoveRange(key, lo, hi)
            }
            OP_INSERT_IF_ABSENT => {
                point("insert_if_absent")?;
                Staged::InsertIfAbsent(key, lo)
            }
            OP_REMOVE_IF_PRESENT => {
                point("remove_if_present")?;
                Staged::RemoveIfPresent(key, lo)
            }
            OP_TAKE_FIRST_ABSENT => {
                range_bounds(i, lo, hi)?;
                let n = counts
                    .filter(|c| arrow_array::Array::is_valid(*c, i))
                    .map(|c| c.value(i))
                    .ok_or_else(|| {
                        Status::invalid_argument(format!(
                            "row {i} takes first absent ordinals but the batch has no \
                             `count` for it"
                        ))
                    })?;
                let n = u32::try_from(n).ok().filter(|&n| n >= 1).ok_or_else(|| {
                    Status::invalid_argument(format!(
                        "row {i} asks for {n} ordinals; a take needs 1 to {}",
                        u32::MAX
                    ))
                })?;
                let also = alsos
                    .filter(|c| arrow_array::Array::is_valid(*c, i))
                    .map(|c| c.value(i));
                Staged::TakeFirstAbsent(Box::new(TakeRow {
                    key,
                    lo,
                    hi,
                    n,
                    also,
                }))
            }
            OP_DELETE_KEY => {
                if lo != 0 || hi != 0 {
                    return Err(Status::invalid_argument(format!(
                        "row {i} deletes key {key} but carries bounds {lo}..={hi}; \
                         a whole-key delete names no range"
                    )));
                }
                Staged::DeleteKey(key)
            }
            other => {
                return Err(Status::invalid_argument(format!(
                    "row {i} has op {other}; expected {OP_INSERT} insert, {OP_REMOVE} \
                     remove, {OP_INSERT_RANGE} insert_range, {OP_REMOVE_RANGE} \
                     remove_range, {OP_DELETE_KEY} delete_key, {OP_INSERT_IF_ABSENT} \
                     insert_if_absent, {OP_REMOVE_IF_PRESENT} remove_if_present, or \
                     {OP_TAKE_FIRST_ABSENT} take_first_absent"
                )))
            }
        });
    }
    Ok(staged)
}

/// Inclusive bounds must not be inverted.
///
/// The core would treat `lo > hi` as an empty range and do nothing, which is a
/// silent no-op for what is almost always a transposed pair of arguments.
#[cfg(feature = "server")]
fn range_bounds(row: usize, lo: u64, hi: u64) -> Result<(), Status> {
    if lo > hi {
        return Err(Status::invalid_argument(format!(
            "row {row} has an inverted range {lo}..={hi}; bounds are inclusive and ascending"
        )));
    }
    Ok(())
}

/// One transaction's staged work.
///
/// Holds a live `WriteBatch` rather than a list of tuples, because
/// `WriteBatch` owns a refcounted `Db` handle and is therefore `'static` --
/// accumulating straight into it means commit is one call with no second
/// representation to keep in step.
#[cfg(feature = "server")]
struct PendingWrite {
    batch: yesno_core::WriteBatch,
    rows: u64,
    /// Staged operations so far, bounded by [`MAX_TRANSACTION_ROWS`].
    ///
    /// Distinct from `rows`, which is the ordinal total this transaction will write. For the
    /// pair and mutation wires the two are equal; for a container wire one operation carries
    /// up to 65 536 ordinals, and bounding the ordinals would refuse a dense page outright.
    ops: u64,
    /// Container payload bytes staged so far, bounded by
    /// [`MAX_TRANSACTION_CONTAINER_BYTES`].
    ///
    /// Tracked beside `rows` rather than folded into it, because the two bound different
    /// things: `rows` is what the caller wrote and `container_bytes` is what the server is
    /// holding to write it. A container row is one chunk of up to 65 536 ordinals, so the
    /// row total cannot bound the memory and the byte total cannot bound the work.
    container_bytes: u64,
    deadline: std::time::Instant,
    /// Who opened this transaction, when the host said. See [`CallerIdentity`].
    ///
    /// **A bound is not an owner**, which is what this closes. The caps on open
    /// transactions, staged rows and the reclaim deadline limit how much damage
    /// a stranger with a handle can do; they do not stop it. Any caller that
    /// learned a handle -- from a log, a proxy, or the `do_put` descriptor it
    /// travels in -- could stage into, commit or abort someone else's
    /// transaction.
    owner: Option<CallerIdentity>,
    /// Why this transaction may no longer be committed, if it may not.
    ///
    /// **A staging call is atomic per record batch, not per call**, and that
    /// distinction is not one a caller can act on. The clients split a `stage`
    /// into batches of [`BATCH_ROWS`], and each batch is decoded, bound-checked
    /// and applied before the next arrives -- so a failure in a later batch,
    /// whether validation, the row bound, a decode error or the transport
    /// dropping mid-stream, leaves the earlier batches of that same call
    /// already staged. They cannot be withdrawn: the core `WriteBatch` has no
    /// rollback, and buffering a whole call before applying it would mean
    /// holding up to [`MAX_TRANSACTION_ROWS`] rows twice.
    ///
    /// So the transaction fails closed instead. Any staging call that does not
    /// complete cleanly poisons it, `commit_write` refuses a poisoned
    /// transaction, and `abort_write` is the only way out. The alternative --
    /// documenting that a client *should* abort -- puts the correctness of
    /// every caller in a comment, and the same audit that found this also
    /// found a caller could already commit work the server had refused.
    poisoned: Option<String>,
    /// A `do_put` stream is currently appending to this transaction.
    ///
    /// **Concurrent staging is refused rather than interleaved.** Operations on
    /// one key take effect in the order they were recorded, so the order has to
    /// be one the client can predict -- and arrival order across two HTTP/2
    /// streams is not. Refusing is the simplest rule that keeps "stage clear,
    /// then stage the replacement" meaning what it says; the alternative is
    /// per-stream sequence numbers and a commit that rejects gaps.
    staging: bool,
}

/// Clears [`PendingWrite::staging`] however the stream ends.
///
/// A guard rather than a clear at the end of the loop: `do_put` returns early
/// on a decode error, an expired deadline and a row-bound breach, and a leaked
/// flag would make the transaction permanently unstageable while still
/// appearing open.
#[cfg(feature = "server")]
struct StagingGuard {
    writes: Arc<std::sync::Mutex<WriteTransactions>>,
    id: u64,
    /// Set once the stream has been consumed without error.
    ///
    /// Everything else -- a validation failure, the row bound, a decode error,
    /// the client vanishing mid-stream -- leaves this false and poisons the
    /// transaction on drop. Putting it here rather than at each error site is
    /// deliberate: an error path added later is poisoned by default, and the
    /// transport failures have no error site to annotate.
    clean: bool,
}

#[cfg(feature = "server")]
impl StagingGuard {
    fn finished(&mut self) {
        self.clean = true;
    }
}

#[cfg(feature = "server")]
impl Drop for StagingGuard {
    fn drop(&mut self) {
        if let Ok(mut w) = self.writes.lock() {
            if let Some(tx) = w.open.get_mut(&self.id) {
                tx.staging = false;
                if !self.clean && tx.poisoned.is_none() {
                    tx.poisoned = Some(
                        "a staging call failed part-way through; rows from its earlier \
                         record batches are staged and cannot be withdrawn"
                            .into(),
                    );
                }
            }
        }
    }
}

/// Who the host says is calling, for requests where it knows.
///
/// This crate authenticates nobody. The host that mounts the service does --
/// `yesno-server` resolves a bearer token, an mTLS client certificate or a
/// kernel-authenticated local peer into a principal -- and it puts the name
/// here, in the request extensions, so that a service which cannot depend on
/// the host's types can still tell two callers apart. The dependency runs
/// host -> flight, so the name has to be carried in a type this crate owns.
///
/// **Absence means the host established no identity, not that the caller is
/// anonymous.** A deployment with no authentication configured never inserts
/// one, and write transactions opened without an identity are unowned and
/// behave exactly as they did before ownership existed. That is deliberate:
/// the alternative is refusing every write on an unauthenticated service.
#[cfg(feature = "server")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallerIdentity(pub std::sync::Arc<str>);

/// The caller's identity, if the host established one.
#[cfg(feature = "server")]
fn caller_of<T>(request: &Request<T>) -> Option<CallerIdentity> {
    request.extensions().get::<CallerIdentity>().cloned()
}

/// Refuse a caller that does not own this transaction.
///
/// `not_found` rather than `permission_denied`, and the distinction is the
/// point: a stranger holding a handle must not learn whether it names a live
/// transaction. `permission_denied` confirms the handle is real, which turns a
/// guessed or logged handle into an oracle for enumerating other callers'
/// work. The message is the same one a handle that was never begun gets.
#[cfg(feature = "server")]
fn check_owner(
    id: u64,
    owner: Option<&CallerIdentity>,
    caller: Option<&CallerIdentity>,
) -> Result<(), Status> {
    match owner {
        // Opened without an identity: unowned, and nothing to enforce.
        None => Ok(()),
        Some(owner) if caller == Some(owner) => Ok(()),
        Some(_) => Err(Status::not_found(format!(
            "write transaction {id} is not open; it was never begun, was aborted, or expired"
        ))),
    }
}

/// Open transactions, plus a bounded memory of committed ones.
#[cfg(feature = "server")]
#[derive(Default)]
struct WriteTransactions {
    open: std::collections::HashMap<u64, PendingWrite>,
    /// `( transaction, version )` for recently committed transactions, oldest
    /// first. Makes `commit` idempotent **within one live service**: a prompt
    /// retry after a lost response finds its own outcome instead of a missing
    /// transaction. See [`COMMIT_MEMORY`] for what this does not promise.
    ///
    /// The owner is remembered with the outcome so that the idempotent replay
    /// below is idempotent *for its own caller* and a stranger holding the
    /// handle is refused rather than told which version it committed at.
    committed: std::collections::VecDeque<(u64, u64, Option<CallerIdentity>)>,
    counter: u64,
    /// Randomly seeded per service, which is what keeps handles from repeating
    /// across a restart.
    ///
    /// Handles used to be a plain counter from zero. A server restarted over
    /// the same database therefore issued handle 1 again, and a delayed
    /// `commit_write` from *before* the restart would resolve whatever
    /// transaction now held that number -- publishing another caller's staged
    /// work under the retrying caller's identity. An audit reproduced it with
    /// no hostile client: two sequential servers and one stale retry.
    ///
    /// `RandomState` is seeded from the OS per process, so hashing the counter
    /// through it yields handles that are unique within a service and do not
    /// recur after one. A dependency-free source is deliberate -- adding one
    /// here would mean a `crate_universe` repin for eight bytes of entropy.
    ///
    /// Non-reuse is a **correctness** property, separate from the ownership
    /// and fencing this surface still lacks: it makes a stale handle fail
    /// closed rather than succeed against the wrong transaction.
    ids: std::collections::hash_map::RandomState,
}

#[cfg(feature = "server")]
impl WriteTransactions {
    /// A handle no live transaction holds and no remembered outcome names.
    fn mint(&mut self) -> u64 {
        use std::hash::{BuildHasher, Hasher};
        loop {
            self.counter += 1;
            let mut h = self.ids.build_hasher();
            h.write_u64(self.counter);
            let id = h.finish();
            // Zero is reserved so that a client's zeroed handle cannot name a
            // real transaction, and a collision -- astronomically unlikely, but
            // free to exclude -- simply draws again.
            if id != 0
                && !self.open.contains_key(&id)
                && !self.committed.iter().any(|(t, _, _)| *t == id)
            {
                return id;
            }
        }
    }
}

#[cfg(feature = "server")]
impl YesnoFlightService {
    /// A lease long enough to cross a `GetFlightInfo` / `DoGet` round trip and
    /// short enough that an abandoned one is not a retention leak.
    pub const DEFAULT_TICKET_LEASE: std::time::Duration = std::time::Duration::from_secs(30);

    /// Long enough to cover one fsync, short enough that a version which will
    /// never arrive is reported quickly. See [`Self::with_visibility_wait`].
    pub const DEFAULT_VISIBILITY_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

    /// Default deadline for an open write transaction. See
    /// [`YesnoFlightService::with_write_ttl`].
    pub const DEFAULT_WRITE_TTL: std::time::Duration = std::time::Duration::from_secs(60);

    /// Override how long an open write transaction survives.
    pub fn with_write_ttl(mut self, write_ttl: std::time::Duration) -> Self {
        self.write_ttl = write_ttl;
        self
    }

    /// Take exclusive staging rights on an open transaction.
    fn claim_staging(
        &self,
        id: u64,
        caller: Option<&CallerIdentity>,
    ) -> Result<StagingGuard, Status> {
        let mut w = self
            .writes
            .lock()
            .map_err(|_| fault("write transaction table poisoned"))?;
        let tx = w
            .open
            .get_mut(&id)
            .ok_or_else(|| Status::not_found(format!("write transaction {id} is not open")))?;
        // Before the deadline sweep and before `staging` is claimed: a
        // stranger must not be able to learn that a handle is live, nor to
        // poison a transaction by dropping a stream it never owned.
        check_owner(id, tx.owner.as_ref(), caller)?;
        if std::time::Instant::now() > tx.deadline {
            w.open.remove(&id);
            return Err(Status::deadline_exceeded(format!(
                "write transaction {id} expired"
            )));
        }
        if tx.staging {
            return Err(Status::failed_precondition(format!(
                "write transaction {id} already has a do_put stream; stage one at a time \
                 so the order operations take effect in is the order you sent them"
            )));
        }
        tx.staging = true;
        Ok(StagingGuard {
            writes: Arc::clone(&self.writes),
            id,
            clean: false,
        })
    }

    pub fn new(db: Arc<Db>) -> Self {
        Self::with_ticket_lease(db, Self::DEFAULT_TICKET_LEASE)
    }

    /// `Duration::ZERO` restores the pre-wait behaviour: a requested version
    /// that is not yet visible is refused immediately.
    pub fn with_visibility_wait(mut self, visibility_wait: std::time::Duration) -> Self {
        self.visibility_wait = visibility_wait;
        self
    }

    /// `Duration::ZERO` disables leasing, restoring the pre-lease behaviour
    /// where `DoGet` re-opens by version and may be refused.
    pub fn with_ticket_lease(db: Arc<Db>, lease_ttl: std::time::Duration) -> Self {
        YesnoFlightService {
            lease_cap: (db.max_readers() / 2).max(1),
            db,
            leases: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            lease_ttl,
            visibility_wait: Self::DEFAULT_VISIBILITY_WAIT,
            writes: Arc::new(std::sync::Mutex::new(WriteTransactions::default())),
            requests: Arc::new(RequestCounts::default()),
            write_ttl: Self::DEFAULT_WRITE_TTL,
        }
    }

    /// The counters this service increments, shared with it.
    ///
    /// Taken **before** the service is moved into a server task, which is the
    /// only time a caller can: `tonic` owns it afterwards.
    pub fn request_counts(&self) -> Arc<RequestCounts> {
        Arc::clone(&self.requests)
    }

    /// Park a clone of `snap` so the version it names survives to `DoGet`.
    ///
    /// Sweeps expired leases on the way in, so no background task is needed:
    /// the only thing that creates leases is the only thing that must retire
    /// them. An expired lease is *released*, never an error — under the
    /// observe-only space policy a lease reports through `live_readers` and the
    /// soft space-amplification threshold, and is not itself an intervention.
    fn hold(&self, snap: &yesno_core::Snapshot) {
        if self.lease_ttl.is_zero() {
            return;
        }
        let now = std::time::Instant::now();
        let mut leases = self.leases.lock().unwrap_or_else(|e| e.into_inner());
        leases.retain(|_, lease| lease.expires > now);
        // Make room under the cap, oldest first. A lease for this same version
        // is replaced below rather than added, so it needs no room.
        while leases.len() >= self.lease_cap && !leases.contains_key(&snap.version()) {
            let Some(oldest) = leases
                .iter()
                .min_by_key(|(_, lease)| lease.expires)
                .map(|(version, _)| *version)
            else {
                break;
            };
            leases.remove(&oldest);
        }
        // `checked_add`, because `Instant + Duration` **panics** on overflow and
        // `with_ticket_lease( db, Duration::MAX )` — the obvious spelling of "never
        // expire" — is a plausible argument to a public constructor. Saturating to
        // a year is indistinguishable from never for a lease held in process
        // memory, and it is a value the clock can actually represent.
        let expires = now
            .checked_add(self.lease_ttl)
            .unwrap_or_else(|| now + std::time::Duration::from_secs(365 * 24 * 60 * 60));
        leases.insert(
            snap.version(),
            TicketLease {
                snap: snap.clone(),
                expires,
            },
        );
    }

    /// A still-live lease for `version`, if one was taken and has not expired.
    fn leased(&self, version: u64) -> Option<yesno_core::Snapshot> {
        let now = std::time::Instant::now();
        let leases = self.leases.lock().unwrap_or_else(|e| e.into_inner());
        leases
            .get(&version)
            .filter(|lease| lease.expires > now)
            .map(|lease| lease.snap.clone())
    }

    /// The key a descriptor names, from `cmd` or a single-element path.
    fn key_of(d: &FlightDescriptor) -> Result<u64, Status> {
        if d.cmd.len() == 8 {
            return Ok(u64::from_le_bytes(d.cmd.as_ref().try_into().unwrap()));
        }
        if let [one] = d.path.as_slice() {
            return one
                .parse::<u64>()
                .map_err(|_| Status::invalid_argument("path must be a u64 key"));
        }
        Err(Status::invalid_argument(
            "descriptor must carry an 8-byte LE key in cmd, or one numeric path element",
        ))
    }

    /// What a descriptor is asking for.
    ///
    /// The expression form is checked **first**, and it is distinguishable
    /// from a bare key by length as well as magic — a key is exactly 8 bytes and
    /// its contents are arbitrary, so one can begin with `YSNX` by coincidence.
    /// See `SetExpr::looks_like_expr`.
    fn request_of(d: &FlightDescriptor) -> Result<Request2, Status> {
        if QueryRequest::looks_like_request(&d.cmd) {
            let q = QueryRequest::decode(&d.cmd)
                .map_err(|e| Status::invalid_argument(format!("bad query request: {e}")))?;
            return Ok(Request2::Expr(q.expression, q.version));
        }
        if SetExpr::looks_like_expr(&d.cmd) {
            // A bare expression payload, at whichever sort its leading tag
            // says. `AnyExpr::decode` is the same parse `SetExpr::decode` was
            // for a set, so this stays backward compatible by construction.
            let e = AnyExpr::decode(&d.cmd)
                .map_err(|e| Status::invalid_argument(format!("bad expression: {e}")))?;
            return Ok(Request2::Expr(e, None));
        }
        Self::key_of(d).map(Request2::Key)
    }
}

/// How many chunks a `do_get` read may visit on the async worker before the
/// rest of it moves to the blocking pool.
///
/// **Why a read starts on the worker at all.** Handing every read to
/// `spawn_blocking` cost a small `DoGet` about four thread switches where
/// `ListActions` takes one: the request bounced from the worker that received
/// it to a blocking-pool thread and back to whichever worker tokio woke. At
/// c=1 that doubled server CPU per read ( 53-70 us against 25-26 us inline )
/// and put the p90 at 95-240 us against 48 us; under load at c=64, inline
/// reads cost 17-19 us of server CPU against 27 us and served 9-20% more
/// ( measured 2026-12-03, JOURNAL *Where a small DoGet's 0.3 ms goes* ).
///
/// **Why only so far.** The blocking pool exists because a read may fault
/// the mmap, and a reactor thread parked on a major fault stalls every task
/// queued behind it. This bound keeps that exposure to what a small read
/// touches: a chunk's payload is at most 8 KiB, so the worker reads at most
/// about 128 KiB of the store. A scan longer than that, which is where a cold
/// store's faults would be, continues on the blocking pool from where the
/// worker stopped.
#[cfg(feature = "server")]
const INLINE_READ_CHUNKS: usize = 16;

/// One item of a read's answer: a batch, or the status the read failed with.
#[cfg(feature = "server")]
type ReadItem = Result<RecordBatch, Status>;

/// What one [`ReadBatches::step`] produced.
#[cfg(feature = "server")]
enum ReadStep {
    Item(ReadItem),
    /// The answer is complete.
    Done,
    /// The budget ran out before the next item. Nothing was consumed, so
    /// the read resumes exactly here.
    OutOfBudget,
}

/// Takes `n` from a budget, or refuses without taking anything. `None` is
/// unlimited.
#[cfg(feature = "server")]
fn spend(budget: &mut Option<usize>, n: usize) -> bool {
    match budget {
        None => true,
        Some(left) if *left >= n => {
            *left -= n;
            true
        }
        Some(_) => false,
    }
}

/// **A `do_get` answer, produced one batch per step.**
///
/// Until 2026-12-03 this was one closure on the blocking pool, sending each
/// batch down a channel. It is a state machine so that a read can **change
/// threads between batches**: `do_get` steps it on the async worker under
/// [`INLINE_READ_CHUNKS`], and if the answer is not finished by then it moves
/// the same value, mid-walk, to `spawn_blocking`. Every field is therefore
/// `Send`, which is why the chunk source is a [`Window`].
///
/// Each phase spends the budget **before** doing the work it pays for, so
/// [`ReadStep::OutOfBudget`] leaves the state exactly where it was.
#[cfg(feature = "server")]
struct ReadBatches {
    t: Ticket,
    /// Held for the whole walk, as the closure held it: the snapshot is what
    /// keeps the ticket's version readable.
    snap: Option<yesno_core::Snapshot>,
    phase: ReadPhase,
}

#[cfg(feature = "server")]
enum ReadPhase {
    /// The snapshot is not open yet.
    Open {
        db: Arc<Db>,
        leases: LeaseMap,
        leased: Option<yesno_core::Snapshot>,
    },
    /// The bitvector arm, lending contiguous windows without copying.
    Lend {
        schema: SchemaRef,
        lent: u64,
    },
    /// The bitvector arm, staging masks for what could not be lent.
    Masks {
        masks: yesno_arrow::MaskStream<Window>,
        schema: SchemaRef,
        staged: Vec<u8>,
        offsets: Vec<i32>,
        emitted: u64,
    },
    /// The container wire.
    Containers {
        src: Window,
        builder: yesno_arrow::ContainerBatchBuilder,
        chunks: u64,
        batches: u64,
    },
    /// The ordinal wire. `ready` holds full batches cut from one chunk, which
    /// can carry up to eight of them.
    Ordinals {
        src: Window,
        schema: SchemaRef,
        buf: Vec<u64>,
        ready: std::collections::VecDeque<RecordBatch>,
        rows: u64,
        batches: u64,
    },
    Done,
}

/// The next chunk inside the ticket's window, with a failure already turned
/// into the status the client sees.
///
/// Positioned at or past `prefix_lo` by construction -- the restricted stream
/// starts there and the materialized one was sought -- so only the upper bound
/// needs enforcing here. The expression arm's stream is not bounded above at
/// all, which is why this ends the walk rather than asserting.
#[cfg(feature = "server")]
fn next_in_window(
    src: &mut Window,
    t: &Ticket,
) -> std::result::Result<Option<(yesno_core::Prefix48, yesno_core::Container)>, Status> {
    match yesno_core::ChunkStream::next_chunk(src) {
        Ok(Some((prefix, _))) if prefix >= t.prefix_hi => Ok(None),
        Ok(v) => Ok(v),
        Err(e) => {
            tracing::warn!(error = %e, "Flight read evaluation failed");
            Err(engine_status(e))
        }
    }
}

/// One batch of the bitvector wire from staged mask bytes.
#[cfg(feature = "server")]
fn mask_batch(schema: &SchemaRef, staged: &mut Vec<u8>, offsets: &mut Vec<i32>) -> RecordBatch {
    let values = arrow_array::BinaryArray::new(
        yesno_arrow::arrow_buffer::OffsetBuffer::new(
            yesno_arrow::arrow_buffer::ScalarBuffer::from(std::mem::replace(offsets, vec![0])),
        ),
        std::mem::take(staged).into(),
        None,
    );
    RecordBatch::try_new(schema.clone(), vec![Arc::new(values)])
        .expect("one binary column of the declared type")
}

/// One batch of the ordinal wire.
#[cfg(feature = "server")]
fn ordinal_batch(schema: &SchemaRef, values: Vec<u64>) -> RecordBatch {
    // `UInt64Array::new(.., None)` and not `from(vec)`: the latter builds a
    // validity buffer this schema forbids.
    let arr = UInt64Array::new(values.into(), None);
    RecordBatch::try_new(schema.clone(), vec![Arc::new(arr)])
        .expect("one column of the declared type")
}

#[cfg(feature = "server")]
impl ReadBatches {
    fn new(t: Ticket, db: Arc<Db>, leases: LeaseMap, leased: Option<yesno_core::Snapshot>) -> Self {
        ReadBatches {
            t,
            snap: None,
            phase: ReadPhase::Open { db, leases, leased },
        }
    }

    /// Whether this read may start on the async worker.
    ///
    /// **A bare key only.** Its walk is bounded by the chunks it visits, which
    /// is what the budget counts. An expression is lowered and materialized
    /// ( `collect_set` ), or evaluated to a vector or a number, before its
    /// first chunk exists, and that work is unbounded in the size of every key
    /// the expression names -- it goes to the blocking pool from the start.
    fn starts_inline(&self) -> bool {
        matches!(self.t.expr, None | Some(AnyExpr::Set(SetExpr::Key(_))))
    }

    fn is_done(&self) -> bool {
        matches!(self.phase, ReadPhase::Done)
    }

    /// Ends the read with `status` as its last item.
    fn fail(&mut self, status: Status) -> ReadStep {
        self.phase = ReadPhase::Done;
        ReadStep::Item(Err(status))
    }

    /// Produces the next item, spending at most `budget` chunks.
    fn step(&mut self, budget: &mut Option<usize>) -> ReadStep {
        loop {
            match &mut self.phase {
                ReadPhase::Done => return ReadStep::Done,
                ReadPhase::Open { .. } => {
                    if !spend(budget, 1) {
                        return ReadStep::OutOfBudget;
                    }
                    let ReadPhase::Open { db, leases, leased } =
                        std::mem::replace(&mut self.phase, ReadPhase::Done)
                    else {
                        unreachable!("matched above")
                    };
                    if let Some(item) = self.open(&db, &leases, leased) {
                        return item;
                    }
                }
                ReadPhase::Lend { schema, lent } => {
                    let t = &self.t;
                    let snap = self.snap.as_ref().expect("opened before lending");
                    // **The borrowed path first.** A window whose chunks are contiguous on
                    // disk is lent as one buffer, so the batch is built without copying a
                    // byte of payload -- measured 9x on that step. Anything the store will
                    // not vouch for ( a gap, a memtable override, a non-bitmap chunk ) comes
                    // back `None` and falls through to the staging walk below, which is
                    // correct for every window.
                    //
                    // **Only for a bare-key ticket.** `dense_span` lends what the *key* holds
                    // on disk, and an expression's answer is computed -- so lending here for
                    // a filtered ticket returns the unfiltered key, which is a wrong answer
                    // and a superset. This file already warned about the shape eighty lines
                    // above: "when the ticket carries a filter it is the authority, not
                    // `t.key`", and the borrow loop was added ignoring it. Found by a review
                    // from a neighbouring session, not by a test: every bitvector test was a
                    // bare-key one, so the whole borrow path was exercised only where
                    // `t.key` happened to be the right answer.
                    if t.expr.is_none() && *lent < t.prefix_hi {
                        let end = (*lent + BITVECTOR_CHUNKS_PER_BATCH as u64).min(t.prefix_hi);
                        if !spend(budget, (end - *lent) as usize) {
                            return ReadStep::OutOfBudget;
                        }
                        // The store says how far it could go, which is not always `end`: a
                        // slab body holds 254 chunks, so a fixed window straddles a boundary
                        // roughly every fourth time and comes back short. Advancing by what
                        // was covered keeps every later slab borrowable, where treating a
                        // short answer as a refusal gathered all of them.
                        if let Some((buf, covered)) =
                            yesno_core::unstable_arrow::dense_span(snap, t.key, *lent, end)
                        {
                            let n = (covered - *lent) as usize;
                            let offsets: Vec<i32> = (0..=n)
                                .map(|i| (i * yesno_core::BITMAP_BYTES) as i32)
                                .collect();
                            let values = arrow_array::BinaryArray::new(
                                yesno_arrow::arrow_buffer::OffsetBuffer::new(
                                    yesno_arrow::arrow_buffer::ScalarBuffer::from(offsets),
                                ),
                                buf,
                                None,
                            );
                            let rb = RecordBatch::try_new(schema.clone(), vec![Arc::new(values)])
                                .expect("one binary column of the declared type");
                            *lent = covered;
                            if *lent >= t.prefix_hi {
                                tracing::debug!(
                                    chunks = t.prefix_hi - t.prefix_lo,
                                    "Flight read lent a bitvector without copying"
                                );
                                self.phase = ReadPhase::Done;
                            }
                            return ReadStep::Item(Ok(rb));
                        }
                    }
                    if *lent >= t.prefix_hi {
                        // Only an empty lend reaches here; a lend that covers the window
                        // ends the read above.
                        self.phase = ReadPhase::Done;
                        return ReadStep::Done;
                    }
                    // `dense` takes an **inclusive** upper bound where the ticket's window is
                    // half-open, hence the `- 1`. Resumed from where the borrow stopped,
                    // because restarting at `prefix_lo` would resend chunks already lent and
                    // a consumer counts values from the stream's start.
                    //
                    // **The inner stream has to be positioned, not only the mask's lower
                    // bound.** `MaskStream::dense` decides which prefixes it *emits*; it pulls
                    // the stream from wherever that stream happens to be. A resumed bound over
                    // an unpositioned stream shifted every value by the number of chunks
                    // already lent, which the differential test caught: its chunk 3 holds a
                    // contiguous range and is therefore a *run*, so the borrow stopped after
                    // chunk 0 and the staging walk re-emitted chunk 0's bits as value 1.
                    //
                    // **A bare key is staged from a prefix-restricted stream rather than from
                    // the whole set**, which is what keeps the cost of a windowed read
                    // proportional to the window instead of to the key. `key_stream_prefix_range`
                    // restricts both the index cursor and the memtable iterator before the plan
                    // is collected and leaves payloads lazy, so it is already positioned and
                    // needs no seek. An expression has no such shortcut: its answer is
                    // computed, so it is materialized here and sought ( `seek` gallops, so that
                    // costs O( log delta ) ).
                    let from = *lent;
                    let schema = schema.clone();
                    match windowed_source(snap, t, from) {
                        Ok(inner) => {
                            let masks =
                                yesno_arrow::MaskStream::dense(inner, from, t.prefix_hi - 1);
                            self.phase = ReadPhase::Masks {
                                masks,
                                schema,
                                staged: Vec::new(),
                                offsets: vec![0],
                                emitted: 0,
                            };
                        }
                        Err(st) => {
                            tracing::warn!(error = %st, "Flight read evaluation failed");
                            return self.fail(st);
                        }
                    }
                }
                ReadPhase::Masks {
                    masks,
                    schema,
                    staged,
                    offsets,
                    emitted,
                } => loop {
                    if !spend(budget, 1) {
                        return ReadStep::OutOfBudget;
                    }
                    match masks.next() {
                        Some(Ok(m)) => {
                            // The mask's own bytes, bit-packed little-endian in ordinal
                            // order -- the layout a bitmap container already holds, which
                            // is why this needs no conversion here and no decoder at the
                            // far end.
                            let bytes = m.mask.values();
                            debug_assert_eq!(bytes.len(), yesno_core::BITMAP_BYTES);
                            staged.extend_from_slice(bytes);
                            offsets.push(staged.len() as i32);
                            *emitted += 1;
                            // `offsets` holds one more entry than there are values.
                            if offsets.len() > BITVECTOR_CHUNKS_PER_BATCH {
                                return ReadStep::Item(Ok(mask_batch(schema, staged, offsets)));
                            }
                        }
                        Some(Err(e)) => return self.fail(engine_status(e)),
                        None => {
                            tracing::debug!(chunks = *emitted, "Flight read produced a bitvector");
                            let last =
                                (offsets.len() > 1).then(|| mask_batch(schema, staged, offsets));
                            self.phase = ReadPhase::Done;
                            return match last {
                                Some(rb) => ReadStep::Item(Ok(rb)),
                                None => ReadStep::Done,
                            };
                        }
                    }
                },
                // **The dense arm, and it is a different walk rather than a
                // different encoding of the same walk.** The ordinal path below
                // visits every set bit; this one visits every *chunk* and ships the
                // payload roaring already chose, so a dense chunk costs 8 KiB where
                // its ordinals cost 512 KiB. `codec::encode` through
                // `ContainerBatchBuilder` is the same function the page store and
                // the `.roaring` writer use, so there is no second encoder here.
                ReadPhase::Containers {
                    src,
                    builder,
                    chunks,
                    batches,
                } => loop {
                    if !spend(budget, 1) {
                        return ReadStep::OutOfBudget;
                    }
                    match next_in_window(src, &self.t) {
                        Err(st) => return self.fail(st),
                        Ok(Some((prefix, c))) => {
                            builder.push(self.t.key, prefix, &c);
                            *chunks += 1;
                            // Bounded by chunks rather than by rows: one row here is a
                            // whole container, so `BATCH_ROWS` containers would be up to
                            // 8 KiB each and a single batch could reach half a gigabyte.
                            if builder.len() >= CONTAINER_BATCH_ROWS {
                                match builder.finish() {
                                    Ok(Some(rb)) => {
                                        *batches += 1;
                                        return ReadStep::Item(Ok(rb));
                                    }
                                    Ok(None) => {}
                                    Err(e) => return self.fail(engine_status(e)),
                                }
                            }
                        }
                        Ok(None) => {
                            let last = builder.finish();
                            if let Ok(Some(_)) = last {
                                *batches += 1;
                            }
                            tracing::debug!(
                                chunks = *chunks,
                                batches = *batches,
                                "Flight read produced containers"
                            );
                            self.phase = ReadPhase::Done;
                            return match last {
                                Ok(Some(rb)) => ReadStep::Item(Ok(rb)),
                                Ok(None) => ReadStep::Done,
                                Err(e) => ReadStep::Item(Err(engine_status(e))),
                            };
                        }
                    }
                },
                ReadPhase::Ordinals {
                    src,
                    schema,
                    buf,
                    ready,
                    rows,
                    batches,
                } => loop {
                    if let Some(rb) = ready.pop_front() {
                        *batches += 1;
                        return ReadStep::Item(Ok(rb));
                    }
                    if !spend(budget, 1) {
                        return ReadStep::OutOfBudget;
                    }
                    match next_in_window(src, &self.t) {
                        Err(st) => return self.fail(st),
                        Ok(Some((prefix, c))) => {
                            // The ordinals of one chunk, which is what the container
                            // already holds: `chunk_base` supplies the high 48 bits and
                            // the iterator the low 16.
                            let base = yesno_core::chunk_base(prefix);
                            for v in c.iter() {
                                buf.push(base | v as u64);
                                *rows += 1;
                                if buf.len() == BATCH_ROWS {
                                    let b = std::mem::replace(buf, Vec::with_capacity(BATCH_ROWS));
                                    ready.push_back(ordinal_batch(schema, b));
                                }
                            }
                        }
                        Ok(None) => {
                            let last = (!buf.is_empty())
                                .then(|| ordinal_batch(schema, std::mem::take(buf)));
                            if last.is_some() {
                                *batches += 1;
                            }
                            tracing::debug!(
                                rows = *rows,
                                batches = *batches,
                                "Flight read produced"
                            );
                            self.phase = ReadPhase::Done;
                            return match last {
                                Some(rb) => ReadStep::Item(Ok(rb)),
                                None => ReadStep::Done,
                            };
                        }
                    }
                },
            }
        }
    }

    /// Opens the snapshot and picks the walk. Returns an item when the answer
    /// is already complete: a failure, or one of the two non-set sorts.
    fn open(
        &mut self,
        db: &Db,
        leases: &LeaseMap,
        leased: Option<yesno_core::Snapshot>,
    ) -> Option<ReadStep> {
        let t = &self.t;
        // At **the ticket's** version, not at whatever is current.
        //
        // This is the field's entire purpose, and until 2026-08-29 nothing
        // read it: `do_get` opened a fresh snapshot, so a client that called
        // `get_flight_info` and then `do_get` across a write was handed a
        // row count and then a different number of rows. Worse for the case
        // the field exists for — a coordinator fanning one query across N
        // endpoints — each endpoint answered from its own instant and the
        // union was a set that never existed.
        //
        // Version `0` means "whatever is current" and is not a ticket this
        // service mints; it is what a hand-built or truncated ticket
        // carries, and honouring it as a version would refuse every such
        // caller with `VersionReclaimed` the moment the database checkpoints.
        let snap = match t.version {
            0 => open_with_room(leases, || db.snapshot()),
            // The lease first: it is the same snapshot `GetFlightInfo`
            // answered from, so a checkpoint in between cannot refuse it.
            // Falling back to `snapshot_at` is deliberate rather than
            // an error — a ticket may outlive its lease, or be minted by
            // another process, and refusing those would be a regression.
            v => match leased {
                Some(snap) => Ok(snap),
                None => open_with_room(leases, || db.snapshot_at(v)),
            },
        };
        // A snapshot evicted under `AbortOldestReader` fails here or in the
        // walk, and either way it reaches the client as the read's last item.
        let snap = match snap {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!(error = %e, "Flight read could not open its snapshot");
                return Some(self.fail(engine_status(e)));
            }
        };
        // When the ticket carries a filter it is the authority, not
        // `t.key`. Falling back to the bare key here would return a
        // **superset** — every row the client asked to exclude — and
        // nothing downstream would notice.
        // The two non-set sorts answer a whole result in one batch and
        // return here; only a set streams. They are handled before the
        // set path rather than inside it because a vector and a scalar
        // have no ordinal stream to filter by prefix.
        let whole = match &t.expr {
            Some(AnyExpr::VecInt(v)) => Some(match expr::vec_int(v, &snap) {
                Ok(values) => {
                    let arr = UInt64Array::new(values.into(), None);
                    Ok(RecordBatch::try_new(vec_int_schema(), vec![Arc::new(arr)])
                        .expect("one column of the declared type"))
                }
                Err(e) => {
                    tracing::warn!(error = %e, "Flight vector evaluation failed");
                    Err(engine_status(e))
                }
            }),
            Some(AnyExpr::Big(b)) => Some(match expr::big(b, &snap) {
                Ok(v) => Ok(big_batch(&[v])),
                Err(e) => {
                    tracing::warn!(error = %e, "Flight integer evaluation failed");
                    Err(engine_status(e))
                }
            }),
            Some(AnyExpr::VecBig(v)) => Some(match expr::vec_big(v, &snap) {
                Ok(values) => Ok(big_batch(&values)),
                Err(e) => {
                    tracing::warn!(error = %e, "Flight vector evaluation failed");
                    Err(engine_status(e))
                }
            }),
            _ => None,
        };
        if let Some(item) = whole {
            self.phase = ReadPhase::Done;
            return Some(ReadStep::Item(item));
        }
        // **A wholly materialized bitvector over the ticket's window.**
        // Every chunk in `[ prefix_lo, prefix_hi )` including the ones the
        // set does not touch, so the consumer gets one contiguous bit per
        // ordinal position and needs no decoder at all.
        //
        // **Before the load below, and that placement is the point.** This arm
        // answers a *window*, and for a bare key it can answer one without
        // materializing the key at all -- the borrow lends the window's bytes and
        // the staging fallback reads a prefix-restricted stream. Loading first made
        // a 64-chunk read of a 1024-chunk key cost 0.89 ms against 0.56 ms for the
        // same bytes from a key that held only them, a 0.33 ms penalty for data the
        // client did not ask for and the server then dropped unused ( measured
        // 2026-10-02, with the gap first identified against Redis `GETRANGE` by a
        // neighbouring session ). An invalid window is now also refused before any
        // read, rather than after an 8 MiB one.
        if t.wire == SetWire::Bitvector {
            let span = t.prefix_hi.saturating_sub(t.prefix_lo);
            // Refused rather than clipped: a narrower answer than was asked
            // for is indistinguishable to the caller from a sparser set.
            if span == 0 || span > BITVECTOR_MAX_CHUNKS {
                return Some(self.fail(Status::invalid_argument(format!(
                    "a materialized bitvector spans its prefix window, and this \
                     ticket names {span} chunks against a limit of \
                     {BITVECTOR_MAX_CHUNKS}; narrow prefix_lo..prefix_hi"
                ))));
            }
            let schema = yesno_arrow::bitvector_schema(
                yesno_core::chunk_base(t.prefix_lo),
                yesno_core::CHUNK_CARD,
            );
            self.phase = ReadPhase::Lend {
                schema,
                lent: t.prefix_lo,
            };
            self.snap = Some(snap);
            return None;
        }
        // **One windowed chunk source for the two remaining arms.** A bare key reads
        // a prefix-restricted stream, so a narrow window of a large key costs the
        // window and not the key: `key_stream_prefix_range` restricts both the index
        // cursor and the memtable iterator before the plan is collected, and leaves
        // payloads lazy. An expression has no such shortcut -- its answer is
        // computed -- so it is materialized and sought, exactly as the bitvector arm
        // above does.
        //
        // Both arms used to load the whole key and discard the out-of-window part
        // with a `continue`. On the bitvector path that cost a 64-chunk read of a
        // 1024-chunk key 0.52-0.65 ms against 0.25-0.35 ms for the same bytes from a
        // key holding only them, and scoping the read removed the penalty entirely
        // ( measured 2026-10-02 ).
        //
        // **An unmodified ticket is unaffected, which is what makes this safe for the
        // default wire.** `Ticket::whole_key` spans `0..2^48`, so a restricted stream
        // over it covers everything and the walk is the one it always was. Only a
        // client that narrowed the window itself reads less -- and such a client has
        // departed from the endpoint `get_flight_info` advertised, so the
        // `total_records` minted for that endpoint was never a promise about it.
        let src = match windowed_source(&snap, t, t.prefix_lo) {
            Ok(s) => s,
            Err(st) => {
                tracing::warn!(error = %st, "Flight read evaluation failed");
                return Some(self.fail(st));
            }
        };
        self.phase = if t.wire == SetWire::Containers {
            ReadPhase::Containers {
                src,
                builder: yesno_arrow::ContainerBatchBuilder::new(),
                chunks: 0,
                batches: 0,
            }
        } else {
            ReadPhase::Ordinals {
                src,
                schema: ordinals_schema(),
                buf: Vec::with_capacity(BATCH_ROWS),
                ready: std::collections::VecDeque::new(),
                rows: 0,
                batches: 0,
            }
        };
        self.snap = Some(snap);
        None
    }
}

#[cfg(feature = "server")]
#[tonic::async_trait]
impl FlightService for YesnoFlightService {
    type HandshakeStream = BoxStream<'static, Result<HandshakeResponse, Status>>;
    type ListFlightsStream = BoxStream<'static, Result<FlightInfo, Status>>;
    type DoGetStream = BoxStream<'static, Result<FlightData, Status>>;
    type DoPutStream = BoxStream<'static, Result<PutResult, Status>>;
    type DoExchangeStream = BoxStream<'static, Result<FlightData, Status>>;
    type DoActionStream = BoxStream<'static, Result<arrow_flight::Result, Status>>;
    type ListActionsStream = BoxStream<'static, Result<ActionType, Status>>;

    async fn handshake(
        &self,
        _r: Request<Streaming<HandshakeRequest>>,
    ) -> Result<Response<Self::HandshakeStream>, Status> {
        Err(Status::unimplemented("no authentication handshake in v1"))
    }

    /// One `FlightInfo` per populated key.
    ///
    /// This replaced `Status::unimplemented` with the reason "the key space
    /// is a u64, not an enumerable catalogue". That sentence was true of the
    /// *space* and never of the *contents*: `ChunkKey` packs the key in its high
    /// bits, so the populated subset has always been a walkable B+tree range —
    /// what was missing was `Snapshot::keys`, which the PostgreSQL index access
    /// method's `ambulkdelete` finally required.
    ///
    /// `total_records` is **not** filled in per key. Doing so would mean one
    /// `cardinality` call per key, turning a catalogue listing into a scan of
    /// the whole index; a caller that wants a count asks `get_flight_info` for
    /// the key it cares about. Do not "improve" this by counting eagerly.
    #[tracing::instrument(name = "yesno.flight.list_flights", skip_all, err)]
    async fn list_flights(
        &self,
        _r: Request<Criteria>,
    ) -> Result<Response<Self::ListFlightsStream>, Status> {
        let db = self.db.clone();
        let leases = Arc::clone(&self.leases);
        let span = tracing::Span::current();
        // `spawn_blocking`: walking the index can fault the mmap, and parking a
        // reactor thread on a major fault is how an async server stalls
        // invisibly — the same rule `do_get` follows.
        let keys = tokio::task::spawn_blocking(move || {
            span.in_scope(move || -> Result<Vec<(u64, u64)>, Status> {
                let snap = open_with_room(&leases, || db.snapshot()).map_err(engine_status)?;
                let version = snap.version();
                let keys = snap.keys().map_err(engine_status)?;
                Ok(keys.into_iter().map(|k| (k, version)).collect())
            })
        })
        .await
        .map_err(|e| fault(e.to_string()))??;

        let schema = ordinals_schema();
        let infos: Vec<Result<FlightInfo, Status>> = keys
            .into_iter()
            .map(|(key, version)| {
                let t = Ticket::whole_key(version, key);
                FlightInfo::new()
                    .try_with_schema(&schema)
                    .map_err(|e| fault(e.to_string()))
                    .map(|i| {
                        i.with_descriptor(FlightDescriptor::new_cmd(key.to_le_bytes().to_vec()))
                            .with_endpoint(
                                FlightEndpoint::new().with_ticket(FlightTicket::new(t.encode())),
                            )
                            .with_ordered(true)
                    })
            })
            .collect();

        Ok(Response::new(futures::stream::iter(infos).boxed()))
    }

    // **Per-request spans are `debug`**: this one, `do_get` and its
    // `do_get.read` worker span, `do_put` and `do_action`. The daemon prints a
    // record when each span closes (`FmtSpan::CLOSE`), so at the default `info`
    // filter they wrote two lines per request: 170 MB in a one-minute load
    // test, and 16% of yesnod's user CPU in formatting and the span registry
    // (measured 2026-12-02). The operator guide already puts routine
    // per-request detail at `debug`. Failures are logged by whose fault they
    // are: `err(level = "debug")` here, server faults at ERROR in `fault`, and
    // overload at WARN in `engine_status`.
    #[tracing::instrument(
        level = "debug",
        name = "yesno.flight.get_flight_info",
        skip_all,
        fields(query.kind = tracing::field::Empty, query.version = tracing::field::Empty, result.records = tracing::field::Empty),
        err(level = "debug")
    )]
    async fn get_flight_info(
        &self,
        r: Request<FlightDescriptor>,
    ) -> Result<Response<FlightInfo>, Status> {
        self.requests
            .flight_infos
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = r.into_inner();
        let request = Self::request_of(&d)?;
        let query_kind = match &request {
            Request2::Key(_) => "key",
            Request2::Expr(_, _) => "expression",
        };
        tracing::Span::current().record("query.kind", query_kind);
        let requested_version = match &request {
            Request2::Key(_) => None,
            Request2::Expr(_, version) => *version,
        };
        let snap = match requested_version {
            Some(version) => {
                // `spawn_blocking`, because `wait_visible` sleeps. Running it
                // inline would park a reactor thread for the duration, which is
                // the failure this module's header describes for reads.
                //
                // Still `snapshot_at` and not "something at least this new".
                // The version is honoured **exactly**, because that is what a
                // coordinator fanning one query across endpoints depends on.
                // The wait only removes a refusal that was purely about timing.
                let db = self.db.clone();
                let leases = Arc::clone(&self.leases);
                let wait = self.visibility_wait;
                tokio::task::spawn_blocking(move || {
                    if !wait.is_zero() {
                        // A timeout is not itself an error here: `snapshot_at`
                        // is about to produce the *precise* diagnosis, and it
                        // distinguishes "never assigned" from "reclaimed",
                        // which this wait cannot.
                        let _ = db.wait_visible(version, wait);
                    }
                    open_with_room(&leases, || db.snapshot_at(version))
                })
                .await
                .map_err(|e| fault(e.to_string()))?
            }
            None => open_with_room(&self.leases, || self.db.snapshot()),
        }
        .map_err(engine_status)?;
        tracing::Span::current().record("query.version", snap.version());
        // Hold the version open for the `DoGet` this info is minted for.
        self.hold(&snap);

        let (total, t) = match request {
            // Exact, from the index alone: `card_m1` per chunk, no payload
            // touched.
            Request2::Key(key) => {
                // `engine_status`, not a bare `internal`. The comment in `do_get`
                // below records why: collapsing every engine failure to `Internal`
                // leaves a client unable to tell a stale ticket or an evicted
                // snapshot -- both of which it can act on -- from a server fault.
                // That was fixed on the read path where it was found and not swept
                // across this one, so `snapshot_at` three lines above mapped
                // correctly while the count beside it did not.
                let total = snap.cardinality(key).map_err(engine_status)?;
                (total, Ticket::whole_key(snap.version(), key))
            }
            // Exact without materializing an ordinary Boolean result. A top-level
            // view selection likewise uses its dedicated count; folds and expands
            // are explicit eager transform boundaries in the current core API.
            Request2::Expr(e, _) => {
                // `total_records` is per sort, because the sorts do not agree
                // on what a record is: a set answers rows of ordinals, a vector
                // answers one row per constituent, and a single integer answers
                // one row. Counting a vector by `cardinality` would report the
                // wrong shape to a coordinator sizing an endpoint.
                let total = match &e {
                    AnyExpr::Set(set) => expr::cardinality(set, &snap).map_err(engine_status)?,
                    AnyExpr::VecInt(v) => u64::from(v.arity()),
                    AnyExpr::Big(_) => 1,
                    AnyExpr::VecBig(v) => u64::from(v.arity()),
                };
                let mut keys = Vec::new();
                e.keys(&mut keys);
                // `key` names the primary posting list so a coordinator can
                // route without decoding the expression; the expression remains
                // the authority on what to return.
                let primary = keys.first().copied().unwrap_or(0);
                (total, Ticket::with_expr(snap.version(), primary, e))
            }
        };
        tracing::Span::current().record("result.records", total);

        let info = FlightInfo::new()
            .try_with_schema(&schema_for(&t))
            .map_err(|e| fault(e.to_string()))?
            .with_descriptor(d)
            .with_endpoint(FlightEndpoint::new().with_ticket(FlightTicket::new(t.encode())))
            .with_total_records(total as i64)
            // Bytes are not known without reading, and a guess would be worse
            // than the honest -1 the builder defaults to.
            .with_ordered(true);
        Ok(Response::new(info))
    }

    async fn poll_flight_info(
        &self,
        _r: Request<FlightDescriptor>,
    ) -> Result<Response<PollInfo>, Status> {
        Err(Status::unimplemented("queries here are not long-running"))
    }

    async fn get_schema(
        &self,
        _r: Request<FlightDescriptor>,
    ) -> Result<Response<SchemaResult>, Status> {
        let opts = arrow_flight::IpcMessage::try_from(SchemaAsIpc::new(
            &ordinals_schema(),
            &arrow_ipc::writer::IpcWriteOptions::default(),
        ))
        .map_err(|e| fault(e.to_string()))?;
        Ok(Response::new(SchemaResult { schema: opts.0 }))
    }

    #[tracing::instrument(
        level = "debug",
        name = "yesno.flight.do_get",
        skip_all,
        fields(query.version = tracing::field::Empty, query.expression = tracing::field::Empty),
        err(level = "debug")
    )]
    async fn do_get(
        &self,
        r: Request<FlightTicket>,
    ) -> Result<Response<Self::DoGetStream>, Status> {
        self.requests
            .do_gets
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let raw = r.into_inner().ticket;
        let t = Ticket::decode(&raw).ok_or_else(|| Status::invalid_argument("malformed ticket"))?;
        // A bare-key expression names its key twice, once in the header and
        // once in the expression, and the server always mints the two equal.
        // A client building its own ticket can make them disagree, and the
        // header's key also labels every row returned, so neither can simply
        // win: refuse. Until 2026-11-30 the header silently won, and an
        // external client that left it at 0 read key 0's empty set.
        if let Some(AnyExpr::Set(SetExpr::Key(k))) = &t.expr {
            if *k != t.key {
                return Err(Status::invalid_argument(format!(
                    "the ticket names key {} in its header and key {k} in its expression; \
                     they must agree",
                    t.key
                )));
            }
        }
        let db = self.db.clone();
        let leases = Arc::clone(&self.leases);
        // Resolved here, not inside the read: the read owns `db` alone, and
        // the lease map belongs to the service.
        let leased = self.leased(t.version);
        tracing::Span::current().record("query.version", t.version);
        tracing::Span::current().record("query.expression", t.expr.is_some());

        // Taken before the ticket moves into the read, and from the same
        // function `get_flight_info` advertised with. The encoder below states
        // the schema a third time, and a mismatch there is what a client sees
        // as a corrupt stream rather than an error.
        let stream_schema = schema_for(&t);

        let worker_span = tracing::debug_span!(
            "yesno.flight.do_get.read",
            query.version = t.version,
            query.expression = t.expr.is_some(),
        );
        let mut read = ReadBatches::new(t, db, leases, leased);

        // **The first part on this worker, the rest on the blocking pool.** A
        // bare-key read steps here until it finishes, produces its first batch,
        // or spends `INLINE_READ_CHUNKS`; most answers end inside that, and then
        // the read never changes threads. Anything left, and every expression
        // read, continues on `spawn_blocking`, because reading may fault the
        // mmap and a reactor thread parked on a major fault stalls invisibly.
        // See `INLINE_READ_CHUNKS` for the measurement and the bound.
        let mut head: Vec<ReadItem> = Vec::new();
        let mut budget = Some(if read.starts_inline() {
            INLINE_READ_CHUNKS
        } else {
            0
        });
        let finished = worker_span.in_scope(|| match read.step(&mut budget) {
            ReadStep::Item(item) => {
                head.push(item);
                read.is_done()
            }
            ReadStep::Done => true,
            ReadStep::OutOfBudget => false,
        });
        let rest: BoxStream<'static, ReadItem> = if finished {
            futures::stream::empty().boxed()
        } else {
            let (tx, rx) = tokio::sync::mpsc::channel::<ReadItem>(4);
            tokio::task::spawn_blocking(move || {
                worker_span.in_scope(move || {
                    // A panic here used to drop the sender, and the stream then
                    // ended as if the answer were complete: fewer rows under an
                    // OK status. It is caught and reported as a fault instead.
                    let walked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let mut unlimited = None;
                        loop {
                            match read.step(&mut unlimited) {
                                ReadStep::Item(item) => {
                                    if tx.blocking_send(item).is_err() {
                                        tracing::debug!("Flight read receiver closed early");
                                        return;
                                    }
                                }
                                ReadStep::Done => return,
                                ReadStep::OutOfBudget => unreachable!("the budget is unlimited"),
                            }
                        }
                    }));
                    if walked.is_err() {
                        let _ = tx.blocking_send(Err(fault(
                            "the read panicked before its answer was complete",
                        )));
                    }
                })
            });
            tokio_stream::wrappers::ReceiverStream::new(rx).boxed()
        };

        // `FlightError::Tonic` in and back out again, so the status a read
        // failed with is the status the client sees.
        //
        // This used to be `ExternalError(Box::new(e))` in and
        // `Status::internal(e.to_string())` out, and the pair silently collapsed
        // **every** read-path failure to `Internal` — the code survived only as
        // text inside the message, as `External error: code: '…'`. A client
        // switching on `code()` therefore saw one value for a stale ticket, an
        // evicted snapshot and a genuine server fault alike, and the first two
        // are things it can act on: ask for a new ticket, retry at a newer
        // snapshot. Found while asserting on the codes rather than on the
        // messages, which is the only way this shows up.
        let batches = futures::stream::iter(head)
            .chain(rest)
            .map_err(|e| arrow_flight::error::FlightError::Tonic(Box::new(e)));
        let stream = FlightDataEncoderBuilder::new()
            .with_schema(stream_schema)
            .build(batches)
            .map_err(|e| match e {
                arrow_flight::error::FlightError::Tonic(s) => *s,
                // Encoding failed rather than reading — that really is ours.
                other => fault(other.to_string()),
            });
        Ok(Response::new(stream.boxed()))
    }

    #[tracing::instrument(
        level = "debug",
        name = "yesno.flight.do_put",
        skip_all,
        fields(operation = tracing::field::Empty, batches = tracing::field::Empty, rows = tracing::field::Empty),
        err(level = "debug")
    )]
    async fn do_put(
        &self,
        r: Request<Streaming<FlightData>>,
    ) -> Result<Response<Self::DoPutStream>, Status> {
        self.requests
            .do_puts
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Taken before `into_inner`, which drops the extensions the host put
        // the identity in.
        let caller = caller_of(&r);
        // The mode rides on the **first message's** descriptor, and reading it
        // means peeking the stream before handing it to the decoder — a
        // `FlightRecordBatchStream` consumes the descriptor without exposing it.
        // The peeked message is chained back so no data is lost.
        let mut inner = r.into_inner();
        let first = inner.next().await.transpose().map_err(|e| {
            Status::invalid_argument(format!("do_put stream failed immediately: {e}"))
        })?;
        let mode = put_mode(
            first
                .as_ref()
                .and_then(|d| d.flight_descriptor.as_ref())
                .map(|d| d.cmd.as_ref()),
        )?;
        let operation = mode.name();
        tracing::Span::current().record("operation", operation);

        let head = futures::stream::iter(first.map(Ok));
        let stream = head
            .chain(inner)
            .map_err(|e| arrow_flight::error::FlightError::ExternalError(Box::new(e)));
        let mut decoded =
            arrow_flight::decode::FlightRecordBatchStream::new_from_flight_data(stream);

        let mut rows = 0u64;
        let mut batch_count = 0u64;
        let mut version = 0u64;
        let mut taken: Vec<(u32, Vec<u64>)> = Vec::new();
        // `apply`'s own running totals, the counterparts of `tx.ops` and
        // `tx.container_bytes`. `rows` is what the caller wrote; `ops` is what the server is
        // holding to write it, and only the latter is a memory bound.
        let mut ops = 0u64;
        let mut container_bytes = 0u64;

        // One accumulating batch for the whole stream, for the modes whose
        // point is that every row becomes visible at the same instant.
        // `Insert` and `Remove` keep their per-record-batch commit: changing
        // that would alter what an existing client's version means.
        let mut pending = match mode {
            PutMode::Apply => Some(self.db.batch()),
            _ => None,
        };

        // Claimed for the whole stream, released by the guard however it ends.
        let mut _staging = match mode {
            PutMode::Txn(id) => Some(self.claim_staging(id, caller.as_ref())?),
            _ => None,
        };

        while let Some(b) = decoded.next().await {
            let b = b.map_err(|e| Status::invalid_argument(e.to_string()))?;
            let batch_rows = b.num_rows() as u64;

            match mode {
                PutMode::Insert | PutMode::Remove => {
                    let db = self.db.clone();
                    let remove = matches!(mode, PutMode::Remove);

                    // `spawn_blocking`, for the same reason `do_get` uses it and
                    // a stronger one. A commit appends to the WAL and **fsyncs**,
                    // and it may synchronously trigger a whole checkpoint —
                    // serializing dirty chunks, rebuilding the index and syncing
                    // again, which is seconds of work under a sustained ingest.
                    //
                    // Awaited before the next batch is pulled, so "one batch, one
                    // commit" still holds and batches still commit in the order
                    // they arrived.
                    let commit_span = tracing::debug_span!(
                        "yesno.flight.do_put.commit",
                        batch = batch_count + 1,
                        rows = batch_rows,
                        operation,
                    );
                    let n = tokio::task::spawn_blocking(move || {
                        commit_span.in_scope(move || -> Result<(u64, u64), Status> {
                            let mut wb = db.batch();
                            let staged = stage_pairs(&mut wb, &b, remove)?;
                            let committed = wb.commit().map_err(engine_status)?;
                            tracing::debug!(
                                version = committed.version,
                                changed = committed.changed,
                                "Flight ingest batch committed"
                            );
                            Ok((staged, committed.version))
                        })
                    })
                    .await
                    .map_err(|e| fault(e.to_string()))??;
                    rows += n.0;
                    // The **last** batch's version, which is the highest.
                    version = version.max(n.1);
                }
                PutMode::Apply => {
                    let (staged, batch_bytes) = decode_put_batch(&b)?;
                    let staged_rows = staged_rows(&staged);
                    let staged_ops = staged_ops(&staged);
                    // Checked before applying. `apply` discards its batch on
                    // any error, so the ordering matters less here than in a
                    // transaction, but the two paths should not differ in when
                    // a bound is enforced.
                    if ops + staged_ops > MAX_TRANSACTION_ROWS {
                        return Err(Status::resource_exhausted(format!(
                            "apply exceeded {MAX_TRANSACTION_ROWS} staged rows; \
                             split the work or use a write transaction"
                        )));
                    }
                    if container_bytes + batch_bytes > MAX_TRANSACTION_CONTAINER_BYTES {
                        return Err(Status::resource_exhausted(format!(
                            "apply exceeded {MAX_TRANSACTION_CONTAINER_BYTES} staged \
                             container payload bytes; split the work across several \
                             apply calls"
                        )));
                    }
                    rows += staged_rows;
                    ops += staged_ops;
                    container_bytes += batch_bytes;
                    apply_staged(pending.as_mut().expect("created for this mode"), staged);
                }
                PutMode::Txn(id) => {
                    // Staged under the lock so the row bound is enforced
                    // against the transaction's running total rather than this
                    // stream's, which is what a caller streaming in several
                    // `do_put` calls is actually accumulating.
                    let mut open = self
                        .writes
                        .lock()
                        .map_err(|_| fault("write transaction table poisoned"))?;
                    let tx = open.open.get_mut(&id).ok_or_else(|| {
                        Status::not_found(format!("write transaction {id} is not open"))
                    })?;
                    if std::time::Instant::now() > tx.deadline {
                        open.open.remove(&id);
                        return Err(Status::deadline_exceeded(format!(
                            "write transaction {id} expired before this batch"
                        )));
                    }
                    // **Decoded, validated and bound-checked before a single
                    // row reaches `tx.batch`.** Both halves of this used to run
                    // the other way round: rows were applied as they were
                    // validated, and the row total was incremented before the
                    // limit was tested. Either error therefore left the
                    // rejected work in the resident batch, and `commit_write`
                    // re-checks neither -- so a caller could commit a
                    // transaction the server had told it was invalid or
                    // over-limit, and an audit demonstrated exactly that.
                    let (staged, batch_bytes) = decode_put_batch(&b)?;
                    let staged_rows = staged_rows(&staged);
                    let staged_ops = staged_ops(&staged);
                    if tx.container_bytes + batch_bytes > MAX_TRANSACTION_CONTAINER_BYTES {
                        // Same treatment as the row bound below, and for the same reason:
                        // nothing from this batch was staged, so what is open is exactly
                        // what was accepted.
                        return Err(Status::resource_exhausted(format!(
                            "write transaction {id} would exceed \
                             {MAX_TRANSACTION_CONTAINER_BYTES} staged container payload \
                             bytes; nothing from this batch was staged, so it can be \
                             committed as it stands or aborted"
                        )));
                    }
                    if tx.ops + staged_ops > MAX_TRANSACTION_ROWS {
                        // Left open rather than aborted: the client asked for
                        // atomicity, so silently discarding half of it is worse
                        // than telling it to abort. Nothing from this batch was
                        // staged, so what is open is exactly what was accepted.
                        return Err(Status::resource_exhausted(format!(
                            "write transaction {id} would exceed {MAX_TRANSACTION_ROWS} \
                             staged rows; nothing from this batch was staged, so it can \
                             be committed as it stands or aborted"
                        )));
                    }
                    apply_staged(&mut tx.batch, staged);
                    tx.rows += staged_rows;
                    tx.ops += staged_ops;
                    tx.container_bytes += batch_bytes;
                    rows += staged_rows;
                }
            }
            batch_count += 1;
        }

        // The stream was consumed without error, so this call staged all of
        // itself or none of it. Anything that returned early above leaves the
        // guard unclean and poisons the transaction on drop.
        if let Some(g) = _staging.as_mut() {
            g.finished();
        }

        // `Apply`'s single commit: every row in the stream becomes visible at
        // one version, which is the whole difference from `Insert`.
        if let Some(wb) = pending {
            let commit_span = tracing::debug_span!(
                "yesno.flight.do_put.commit",
                batches = batch_count,
                rows,
                operation,
            );
            let outcome = tokio::task::spawn_blocking(move || {
                commit_span.in_scope(move || wb.commit_outcome().map_err(engine_status))
            })
            .await
            .map_err(|e| fault(e.to_string()))??;
            version = outcome.committed.version;
            taken = outcome.taken;
        }

        tracing::Span::current().record("batches", batch_count);
        tracing::Span::current().record("rows", rows);
        // `debug`, like the five other per-request completion events in this
        // file: at `info` they were one line per request, see the note on
        // `get_flight_info`'s span.
        tracing::debug!(
            operation,
            batches = batch_count,
            rows,
            "Flight ingest completed"
        );

        // **Sixteen bytes, not eight**, and the widening is the whole content
        // of `no-session-guarantees-on-the-flight-surface`: the engine knew the
        // commit version, this handler logged it, and then threw it away — so a
        // remote client could not name the version its write landed at, could
        // not wait for it, and could not bind a read to it. Rows stay first so
        // the field is read the same way it always was; the version is appended.
        //
        // A `version` of 0 means no batch committed — an empty stream, or a
        // transaction-bound stream whose rows are staged and not yet visible —
        // and is not a version any commit is ever assigned.
        let mut metadata = Vec::with_capacity(16);
        metadata.extend_from_slice(&rows.to_le_bytes());
        metadata.extend_from_slice(&version.to_le_bytes());
        // What each take chose, after the sixteen bytes and only when there
        // was a take: a client that never sends one keeps reading exactly
        // sixteen. See `OP_TAKE_FIRST_ABSENT`.
        for (row, ordinals) in &taken {
            metadata.extend_from_slice(&row.to_le_bytes());
            metadata.extend_from_slice(&(ordinals.len() as u32).to_le_bytes());
            for o in ordinals {
                metadata.extend_from_slice(&o.to_le_bytes());
            }
        }
        let out = futures::stream::once(async move {
            Ok(PutResult {
                app_metadata: metadata.into(),
            })
        });
        Ok(Response::new(out.boxed()))
    }

    async fn do_exchange(
        &self,
        _r: Request<Streaming<FlightData>>,
    ) -> Result<Response<Self::DoExchangeStream>, Status> {
        Err(Status::unimplemented(
            "do_exchange is cut: do_get and do_put cover every case here",
        ))
    }

    #[tracing::instrument(
        level = "debug",
        name = "yesno.flight.do_action",
        skip_all,
        fields(action = tracing::field::Empty),
        err(level = "debug")
    )]
    async fn do_action(
        &self,
        r: Request<Action>,
    ) -> Result<Response<Self::DoActionStream>, Status> {
        // Taken before `into_inner`, which drops the extensions the host put
        // the identity in.
        let caller = caller_of(&r);
        let a = r.into_inner();
        tracing::Span::current().record("action", a.r#type.as_str());
        let body: Vec<u8> = match a.r#type.as_str() {
            "stats" => prost::Message::encode_to_vec(&ServerStats {
                allocated_bytes: self.db.allocated_bytes(),
                deferred_bytes: self.db.deferred_bytes(),
                wal_bytes: self.db.wal_bytes(),
                live_readers: self.db.live_readers() as u64,
                shards: self.db.shard_count() as u64,
                features: FEATURES,
            }),
            ACTION_BEGIN_WRITE => {
                let mut w = self
                    .writes
                    .lock()
                    .map_err(|_| fault("write transaction table poisoned"))?;
                // Swept here rather than on a timer: this crate spawns no
                // tasks of its own, and `begin` is the moment the answer to
                // "is there room" is about to be needed.
                let now = std::time::Instant::now();
                w.open.retain(|_, tx| tx.deadline > now);
                if w.open.len() >= MAX_OPEN_TRANSACTIONS {
                    return Err(Status::resource_exhausted(format!(
                        "{MAX_OPEN_TRANSACTIONS} write transactions are already open"
                    )));
                }
                let id = w.mint();
                w.open.insert(
                    id,
                    PendingWrite {
                        batch: self.db.batch(),
                        rows: 0,
                        ops: 0,
                        container_bytes: 0,
                        poisoned: None,
                        owner: caller.clone(),
                        deadline: now + self.write_ttl,
                        staging: false,
                    },
                );
                tracing::debug!(transaction = id, "write transaction begun");
                id.to_le_bytes().to_vec()
            }
            ACTION_COMMIT_WRITE => {
                let id = u64::from_le_bytes(a.body.as_ref().try_into().map_err(|_| {
                    Status::invalid_argument("commit_write body must be one 8-byte LE transaction")
                })?);
                let taken = {
                    let mut w = self
                        .writes
                        .lock()
                        .map_err(|_| fault("write transaction table poisoned"))?;
                    // **Idempotent by identity.** A retry after a lost response
                    // finds its own outcome and returns the original version
                    // rather than committing a second time. This is the
                    // property a CDC pipe needs to resume after an ambiguous
                    // network failure without risking double application.
                    if let Some((_, version, owner)) =
                        w.committed.iter().find(|(tx, _, _)| *tx == id)
                    {
                        let version = *version;
                        check_owner(id, owner.as_ref(), caller.as_ref())?;
                        tracing::debug!(
                            transaction = id,
                            version,
                            "write transaction commit replayed from memory"
                        );
                        return Ok(Response::new(
                            futures::stream::once(async move {
                                Ok(arrow_flight::Result {
                                    body: version.to_le_bytes().to_vec().into(),
                                })
                            })
                            .boxed(),
                        ));
                    }
                    let tx = w.open.get(&id).ok_or_else(|| {
                        Status::not_found(format!(
                            "write transaction {id} is not open; it was never begun, was \
                             aborted, or expired"
                        ))
                    })?;
                    check_owner(id, tx.owner.as_ref(), caller.as_ref())?;
                    if let Some(why) = &tx.poisoned {
                        return Err(Status::failed_precondition(format!(
                            "write transaction {id} cannot be committed: {why}. Abort it \
                             and stage the work again."
                        )));
                    }
                    if tx.staging {
                        return Err(Status::failed_precondition(format!(
                            "write transaction {id} still has a do_put stream in flight"
                        )));
                    }
                    if std::time::Instant::now() > tx.deadline {
                        w.open.remove(&id);
                        return Err(Status::deadline_exceeded(format!(
                            "write transaction {id} expired before commit; nothing was applied"
                        )));
                    }
                    w.open.remove(&id).expect("checked above")
                };

                let taken_owner = taken.owner.clone();
                let rows = taken.rows;
                let batch = taken.batch;
                let span = tracing::Span::current();
                let version = tokio::task::spawn_blocking(move || {
                    span.in_scope(move || batch.commit().map(|r| r.version))
                })
                .await
                .map_err(|e| fault(e.to_string()))?
                .map_err(engine_status)?;

                {
                    let mut w = self
                        .writes
                        .lock()
                        .map_err(|_| fault("write transaction table poisoned"))?;
                    w.committed.push_back((id, version, taken_owner));
                    while w.committed.len() > COMMIT_MEMORY {
                        w.committed.pop_front();
                    }
                }
                tracing::debug!(
                    transaction = id,
                    version,
                    rows,
                    "write transaction committed"
                );
                version.to_le_bytes().to_vec()
            }
            ACTION_ABORT_WRITE => {
                let id = u64::from_le_bytes(a.body.as_ref().try_into().map_err(|_| {
                    Status::invalid_argument("abort_write body must be one 8-byte LE transaction")
                })?);
                let mut w = self
                    .writes
                    .lock()
                    .map_err(|_| fault("write transaction table poisoned"))?;
                // Aborting something already committed is an error, not a
                // no-op: the caller believes nothing was applied, and a
                // version exists that says otherwise.
                if let Some((_, version, owner)) = w.committed.iter().find(|(tx, _, _)| *tx == id) {
                    let version = *version;
                    check_owner(id, owner.as_ref(), caller.as_ref())?;
                    return Err(Status::failed_precondition(format!(
                        "write transaction {id} already committed at version {version}"
                    )));
                }
                if let Some(tx) = w.open.get(&id) {
                    check_owner(id, tx.owner.as_ref(), caller.as_ref())?;
                }
                // An unknown transaction is *not* an error. It was aborted, or
                // it expired, and either way the caller's intent -- that none of
                // it is visible -- already holds.
                let dropped = w.open.remove(&id).is_some();
                tracing::debug!(transaction = id, dropped, "write transaction aborted");
                0u64.to_le_bytes().to_vec()
            }
            ACTION_CLEAR => {
                let bytes: [u8; 8] = a.body.as_ref().try_into().map_err(|_| {
                    Status::invalid_argument("clear action body must be one 8-byte LE key")
                })?;
                let key = u64::from_le_bytes(bytes);
                let db = self.db.clone();
                let span = tracing::Span::current();
                tokio::task::spawn_blocking(move || {
                    span.in_scope(move || {
                        let mut batch = db.batch();
                        batch.delete_key(key);
                        batch.commit().map(|result| result.version)
                    })
                })
                .await
                .map_err(|e| fault(e.to_string()))?
                .map_err(engine_status)?
                .to_le_bytes()
                .to_vec()
            }
            ACTION_CONTAINS => {
                let bytes: [u8; 16] = a.body.as_ref().try_into().map_err(|_| {
                    Status::invalid_argument(
                        "contains action body must be an 8-byte LE key followed by an 8-byte LE ordinal",
                    )
                })?;
                let key = u64::from_le_bytes(bytes[..8].try_into().unwrap());
                let ordinal = u64::from_le_bytes(bytes[8..].try_into().unwrap());
                let db = self.db.clone();
                let leases = Arc::clone(&self.leases);
                let span = tracing::Span::current();
                let present = tokio::task::spawn_blocking(move || {
                    span.in_scope(move || {
                        open_with_room(&leases, || db.snapshot())?.contains(key, ordinal)
                    })
                })
                .await
                .map_err(|e| fault(e.to_string()))?
                .map_err(engine_status)?;
                u64::from(present).to_le_bytes().to_vec()
            }
            ACTION_INSERT_ONE | ACTION_REMOVE_ONE => {
                let bytes: [u8; 16] = a.body.as_ref().try_into().map_err(|_| {
                    Status::invalid_argument(
                        "point mutation action body must be an 8-byte LE key followed by an 8-byte LE ordinal",
                    )
                })?;
                let key = u64::from_le_bytes(bytes[..8].try_into().unwrap());
                let ordinal = u64::from_le_bytes(bytes[8..].try_into().unwrap());
                let insert = a.r#type == ACTION_INSERT_ONE;
                let db = self.db.clone();
                let span = tracing::Span::current();
                let changed = tokio::task::spawn_blocking(move || {
                    span.in_scope(move || {
                        if insert {
                            db.insert(key, ordinal)
                        } else {
                            db.remove(key, ordinal)
                        }
                    })
                })
                .await
                .map_err(|e| fault(e.to_string()))?
                .map_err(engine_status)?;
                u64::from(changed).to_le_bytes().to_vec()
            }
            other => {
                return Err(Status::invalid_argument(format!(
                    "unknown action `{other}`"
                )));
            }
        };
        let out =
            futures::stream::once(async move { Ok(arrow_flight::Result { body: body.into() }) });
        Ok(Response::new(out.boxed()))
    }

    async fn list_actions(
        &self,
        _r: Request<Empty>,
    ) -> Result<Response<Self::ListActionsStream>, Status> {
        let actions = vec![
            ActionType {
                r#type: "stats".into(),
                description: "space and reader counters, as protobuf".into(),
            },
            ActionType {
                r#type: ACTION_CLEAR.into(),
                description: "atomically clear one key; returns committed version".into(),
            },
            ActionType {
                r#type: ACTION_BEGIN_WRITE.into(),
                description: "open a write transaction; returns its 8-byte LE handle".into(),
            },
            ActionType {
                r#type: ACTION_COMMIT_WRITE.into(),
                description: "publish a write transaction as one version; idempotent per \
                              handle, returns the version"
                    .into(),
            },
            ActionType {
                r#type: ACTION_ABORT_WRITE.into(),
                description: "discard a write transaction's staged work".into(),
            },
            ActionType {
                r#type: ACTION_CONTAINS.into(),
                description: "test one (key, ordinal) pair; returns zero or one".into(),
            },
            ActionType {
                r#type: ACTION_INSERT_ONE.into(),
                description: "atomically insert one pair; returns whether it changed".into(),
            },
            ActionType {
                r#type: ACTION_REMOVE_ONE.into(),
                description: "atomically remove one pair; returns whether it changed".into(),
            },
        ];
        Ok(Response::new(
            futures::stream::iter(actions.into_iter().map(Ok)).boxed(),
        ))
    }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;

    /// What a read produced, comparable: `Status` has no `PartialEq`.
    fn comparable(items: Vec<ReadItem>) -> Vec<Result<RecordBatch, (tonic::Code, String)>> {
        items
            .into_iter()
            .map(|i| i.map_err(|s| (s.code(), s.message().to_string())))
            .collect()
    }

    /// Steps `read` until it is done, with `first` as the budget of the
    /// opening stretch and no budget after it -- the shape `do_get` drives:
    /// a bounded start on the worker, the rest on the blocking pool.
    fn walk(mut read: ReadBatches, first: Option<usize>) -> Vec<ReadItem> {
        let mut out = Vec::new();
        let mut budget = first;
        loop {
            match read.step(&mut budget) {
                ReadStep::Item(i) => out.push(i),
                ReadStep::Done => return out,
                ReadStep::OutOfBudget => budget = None,
            }
        }
    }

    /// **A read cut anywhere answers exactly what an uncut read answers**,
    /// batch for batch.
    ///
    /// `do_get` runs a read's first stretch on the async worker and moves the
    /// same `ReadBatches`, mid-walk, to the blocking pool when the stretch's
    /// budget runs out. That move is only correct if no state is lost or
    /// consumed at the cut, so this cuts every read at every budget from zero
    /// to past its end and compares against one unlimited walk -- over each
    /// wire, a lent and a staged bitvector window, a mask walk cut part way,
    /// ordinal batches cut from inside one chunk, and an expression.
    #[test]
    fn a_read_cut_at_any_budget_answers_what_an_uncut_read_answers() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(
            Db::open_with(
                dir.path(),
                yesno_core::DbOptions {
                    shards: 1,
                    ..Default::default()
                },
            )
            .unwrap(),
        );
        let chunk = |p: u64| p << 16;
        let mut ords: Vec<u64> = Vec::new();
        // Chunks 0..10: bitmaps on disk, which the bitvector arm can lend.
        for p in 0..10 {
            ords.extend((0..65_536u64).step_by(2).map(|i| chunk(p) | i));
        }
        // Chunks 10..30: a few ordinals each, so arrays.
        for p in 10..30 {
            ords.extend([chunk(p) | 1, chunk(p) | 700, chunk(p) | 40_000]);
        }
        // Chunk 31: a run.
        ords.extend((0..65_536u64).map(|i| chunk(31) | i));
        db.insert_many(7, &ords).unwrap();
        db.insert_many(8, &(0..40).map(|p| chunk(p) | 5).collect::<Vec<_>>())
            .unwrap();
        db.checkpoint().unwrap();
        // Memtable overrides, which stop a lend part way through a window.
        db.insert_many(7, &[chunk(5) | 1, chunk(20) | 2]).unwrap();
        let version = db.snapshot().unwrap().version();

        let key = Ticket::whole_key(version, 7);
        let window = |lo: u64, hi: u64| Ticket {
            prefix_lo: lo,
            prefix_hi: hi,
            ..key.clone().with_wire(SetWire::Bitvector)
        };
        let filtered = Ticket::with_expr(
            version,
            7,
            AnyExpr::Set(SetExpr::And(vec![SetExpr::Key(7), SetExpr::Key(8)])),
        );
        let tickets = [
            ("ordinals", key.clone()),
            ("containers", key.clone().with_wire(SetWire::Containers)),
            ("bitvector lent then staged", window(0, 12)),
            ("bitvector lent whole", window(0, 4)),
            ("bitvector staged", window(9, 40)),
            ("bitvector refused", window(0, 0)),
            ("expression ordinals", filtered.clone()),
            (
                "expression bitvector",
                Ticket {
                    prefix_lo: 0,
                    prefix_hi: 40,
                    ..filtered.with_wire(SetWire::Bitvector)
                },
            ),
        ];
        let leases: LeaseMap = Default::default();
        let read = |t: &Ticket| ReadBatches::new(t.clone(), db.clone(), leases.clone(), None);
        for (what, t) in &tickets {
            let whole = comparable(walk(read(t), None));
            assert!(!whole.is_empty(), "{what}: the uncut read produced nothing");
            for b in 0..=80 {
                let cut = comparable(walk(read(t), Some(b)));
                assert_eq!(cut, whole, "{what}: cut after a budget of {b} chunks");
            }
        }

        // And the uncut answer is the right one, so the comparison above is
        // against something.
        let got: Vec<u64> = walk(read(&key), None)
            .into_iter()
            .flat_map(|i| {
                let b = i.unwrap();
                let col = b
                    .column(0)
                    .as_any()
                    .downcast_ref::<UInt64Array>()
                    .unwrap()
                    .clone();
                col.values().to_vec()
            })
            .collect();
        let mut want = ords.clone();
        want.extend([chunk(5) | 1, chunk(20) | 2]);
        want.sort_unstable();
        want.dedup();
        assert_eq!(got, want);
    }

    /// Overload is `resource_exhausted`, the code this service already uses for
    /// its own caps, so a client can back off without reading the message. Both
    /// errors were `Invariant`s that reached clients as `internal` until
    /// 2026-11-30.
    #[test]
    fn overload_is_resource_exhausted_rather_than_internal() {
        let full = CodecError::ReaderRegistryFull {
            which: "the snapshot registry",
        };
        assert_eq!(engine_status(full).code(), tonic::Code::ResourceExhausted);
        assert_eq!(
            engine_status(CodecError::CommitRingFull).code(),
            tonic::Code::ResourceExhausted
        );
        assert_eq!(
            engine_status(CodecError::Invariant("anything else")).code(),
            tonic::Code::Internal
        );
    }
}
