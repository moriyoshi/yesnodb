//! A yesno-shaped client over Apache Flight's mid-level client.
//!
//! [`arrow_flight::FlightClient`] deliberately knows nothing about yesno's
//! descriptors, exact cardinalities, versioned tickets, pair schema, or ingest
//! acknowledgements. [`YesnoClient`] supplies those pieces while retaining
//! access to the underlying Flight client for transport metadata and protocol
//! operations that are not yesno-specific.
//!
//! Planning and fetching are separate operations as well as one-shot helpers.
//! This is important rather than decorative: a [`QueryInfo`] owns the versioned
//! ticket returned alongside its exact cardinality, so callers can cache and
//! reuse that ticket when they need repeatable reads.

use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use arrow_array::{Array, RecordBatch, UInt64Array};
use arrow_flight::decode::FlightRecordBatchStream;
use arrow_flight::encode::FlightDataEncoderBuilder;
use arrow_flight::error::{FlightError, Result};
use arrow_flight::{Action, FlightClient, FlightDescriptor, FlightInfo, Ticket as FlightTicket};
use futures::{Stream, TryStreamExt};
use tonic::codegen::{Body, Bytes, StdError};
use tonic::transport::{Channel, Endpoint};

use crate::mutations_schema;
use crate::{
    pairs_schema, AnyExpr, QueryRequest, ServerStats, SetExpr, Ticket, ACTION_ABORT_WRITE,
    ACTION_BEGIN_WRITE, ACTION_CLEAR, ACTION_COMMIT_WRITE, ACTION_CONTAINS, ACTION_INSERT_ONE,
    ACTION_REMOVE_ONE, BATCH_ROWS, FAILED_ROWS_METADATA, OP_DELETE_KEY, OP_INSERT,
    OP_INSERT_IF_ABSENT, OP_INSERT_RANGE, OP_REMOVE, OP_REMOVE_IF_PRESENT, OP_REMOVE_RANGE,
    OP_TAKE_FIRST_ABSENT, PUT_APPLY, PUT_INSERT, PUT_REMOVE, PUT_TXN_PREFIX,
};

/// An open write transaction.
///
/// Opaque and deliberately *not* a [`crate::Ticket`]. A read ticket names an
/// immutable version and prefix range and is safe to cache, copy and replay; a
/// write handle owns mutable staged state with an expiry and a single
/// resolution. Sharing an encoding would not make their lifecycles the same,
/// and would turn every cached ticket into a potential mutation capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WriteTxn(pub u64);

/// One operation in a mixed batch.
///
/// Ranges are inclusive and are carried as ranges rather than expanded into
/// ordinals: the engine writes one record and one container call per chunk for
/// a range, and expanding client-side throws both away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutation {
    Insert {
        key: u64,
        ordinal: u64,
    },
    Remove {
        key: u64,
        ordinal: u64,
    },
    InsertRange {
        key: u64,
        lo: u64,
        hi: u64,
    },
    RemoveRange {
        key: u64,
        lo: u64,
        hi: u64,
    },
    /// Drop every ordinal under `key`.
    DeleteKey {
        key: u64,
    },
    /// Insert `ordinal` only if it is absent. If it is present, the whole
    /// batch fails `FAILED_PRECONDITION` and nothing in it is applied; see
    /// [`failed_rows`]. Needs [`crate::FEATURE_CONDITIONAL_APPLY`].
    InsertIfAbsent {
        key: u64,
        ordinal: u64,
    },
    /// Remove `ordinal` only if it is present; otherwise the whole batch
    /// fails, as for [`Mutation::InsertIfAbsent`].
    RemoveIfPresent {
        key: u64,
        ordinal: u64,
    },
    /// Insert under `key` the `n` lowest ordinals in `lo..=hi` that are
    /// absent, and the same ordinals under `also` when it is set. Fewer than
    /// `n` free fails the whole batch. The chosen ordinals come back only
    /// through [`YesnoClient::apply_conditional`], so [`YesnoClient::apply`]
    /// and [`YesnoClient::stage`] refuse this row rather than discard them.
    TakeFirstAbsent {
        key: u64,
        lo: u64,
        hi: u64,
        n: u32,
        also: Option<u64>,
    },
}

/// One row as the wire carries it: `mutations_schema`'s four columns, plus
/// the `count` and nullable `also` a take row needs.
struct Row {
    key: u64,
    lo: u64,
    hi: u64,
    op: u8,
    count: Option<u64>,
    also: Option<u64>,
}

impl Mutation {
    fn row(self) -> Row {
        let plain = |key, lo, hi, op| Row {
            key,
            lo,
            hi,
            op,
            count: None,
            also: None,
        };
        match self {
            Mutation::Insert { key, ordinal } => plain(key, ordinal, ordinal, OP_INSERT),
            Mutation::Remove { key, ordinal } => plain(key, ordinal, ordinal, OP_REMOVE),
            Mutation::InsertRange { key, lo, hi } => plain(key, lo, hi, OP_INSERT_RANGE),
            Mutation::RemoveRange { key, lo, hi } => plain(key, lo, hi, OP_REMOVE_RANGE),
            Mutation::DeleteKey { key } => plain(key, 0, 0, OP_DELETE_KEY),
            Mutation::InsertIfAbsent { key, ordinal } => {
                plain(key, ordinal, ordinal, OP_INSERT_IF_ABSENT)
            }
            Mutation::RemoveIfPresent { key, ordinal } => {
                plain(key, ordinal, ordinal, OP_REMOVE_IF_PRESENT)
            }
            Mutation::TakeFirstAbsent {
                key,
                lo,
                hi,
                n,
                also,
            } => Row {
                key,
                lo,
                hi,
                op: OP_TAKE_FIRST_ABSENT,
                count: Some(u64::from(n)),
                also,
            },
        }
    }
}

/// Encode a mixed batch. `refuse_takes_in` names the caller that cannot
/// report a take's chosen ordinals, or is empty for one that can.
///
/// The `count` and `also` columns are added only when a take row is present,
/// so a batch without one stays exactly `mutations_schema()`, which every
/// server that predates conditional rows accepts.
fn mutation_batches(
    mutations: impl IntoIterator<Item = Mutation>,
    refuse_takes_in: &str,
) -> Result<(Vec<RecordBatch>, u64, arrow_schema::SchemaRef)> {
    let rows: Vec<Row> = mutations.into_iter().map(Mutation::row).collect();
    let takes = rows.iter().any(|r| r.count.is_some());
    if takes && !refuse_takes_in.is_empty() {
        return Err(FlightError::protocol(format!(
            "{refuse_takes_in} cannot report the ordinals a TakeFirstAbsent row chooses; \
             use apply_conditional"
        )));
    }
    let sent = u64::try_from(rows.len())
        .map_err(|_| FlightError::protocol("mutation count does not fit in u64"))?;
    let schema = if takes {
        let mut fields: Vec<_> = mutations_schema().fields().iter().cloned().collect();
        fields.push(Arc::new(arrow_schema::Field::new(
            "count",
            arrow_schema::DataType::UInt64,
            true,
        )));
        fields.push(Arc::new(arrow_schema::Field::new(
            "also",
            arrow_schema::DataType::UInt64,
            true,
        )));
        Arc::new(arrow_schema::Schema::new(fields))
    } else {
        mutations_schema()
    };
    if rows.is_empty() {
        return Ok((Vec::new(), 0, schema));
    }
    let mut columns: Vec<arrow_array::ArrayRef> = vec![
        Arc::new(UInt64Array::from_iter_values(rows.iter().map(|r| r.key))),
        Arc::new(UInt64Array::from_iter_values(rows.iter().map(|r| r.lo))),
        Arc::new(UInt64Array::from_iter_values(rows.iter().map(|r| r.hi))),
        Arc::new(arrow_array::UInt8Array::from_iter_values(
            rows.iter().map(|r| r.op),
        )),
    ];
    if takes {
        columns.push(Arc::new(UInt64Array::from_iter(
            rows.iter().map(|r| r.count),
        )));
        columns.push(Arc::new(UInt64Array::from_iter(
            rows.iter().map(|r| r.also),
        )));
    }
    let batch = RecordBatch::try_new(schema.clone(), columns).map_err(FlightError::from)?;
    Ok((vec![batch], sent, schema))
}

/// The ordinals one [`Mutation::TakeFirstAbsent`] row chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The row's index in the batch, counting every row.
    pub row: u32,
    /// The ordinals taken, ascending.
    pub ordinals: Vec<u64>,
}

/// [`YesnoClient::apply_conditional`]'s result: the acknowledgement, and what
/// each take row chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalAck {
    pub ack: Ack,
    pub taken: Vec<Taken>,
}

/// The rows a conditional batch failed on, if `error` is that failure.
///
/// A conditional batch that does not hold fails `FAILED_PRECONDITION` with
/// every failed row's index, ascending, in the `yesno-failed-rows-bin`
/// trailer. Any other error, or a trailer that is not whole `u32`s, gives
/// `None`.
pub fn failed_rows(error: &FlightError) -> Option<Vec<u32>> {
    let FlightError::Tonic(status) = error else {
        return None;
    };
    if status.code() != tonic::Code::FailedPrecondition {
        return None;
    }
    let bytes = status
        .metadata()
        .get_bin(FAILED_ROWS_METADATA)?
        .to_bytes()
        .ok()?;
    if bytes.len() % 4 != 0 {
        return None;
    }
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect(),
    )
}

/// Parse the take section an acknowledgement carries after its 16 bytes: per
/// take row its index ( `u32` ), how many ( `u32` ), then the ordinals
/// ( `u64` each ), all little-endian.
fn decode_taken(mut tail: &[u8]) -> Result<Vec<Taken>> {
    let short = || FlightError::protocol("yesno acknowledgement has a truncated take section");
    let mut taken = Vec::new();
    while !tail.is_empty() {
        let header = tail.get(..8).ok_or_else(short)?;
        let row = u32::from_le_bytes(header[..4].try_into().unwrap());
        let count = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        let body = tail
            .get(8..8 + count.checked_mul(8).ok_or_else(short)?)
            .ok_or_else(short)?;
        let ordinals = body
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| u64::from_le_bytes(*b))
            .collect();
        taken.push(Taken { row, ordinals });
        tail = &tail[8 + count * 8..];
    }
    Ok(taken)
}

/// What the server acknowledged for one ingest call.
///
/// # The version is `Option`, and the reason is wire compatibility
///
/// `do_put`'s `app_metadata` carried **8 bytes** — the row count alone — until
/// 2026-09-12, and a server that predates the change still sends 8. Decoding
/// accepts both widths and reports `None` for the short form, so a new client
/// against an old server degrades to "I cannot tell you the version" rather
/// than to a protocol error.
///
/// `Some( 0 )` never occurs: version 0 is the empty database and no commit is
/// assigned it, so a server that committed nothing ( an empty stream ) also
/// reports `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ack {
    /// Pairs the server accepted and committed.
    pub rows: u64,
    /// The database version at which those rows are present, when the server
    /// reports one.
    pub version: Option<u64>,
}

impl Ack {
    /// Decode an acknowledgement that may carry a take section after its
    /// sixteen bytes, returning that section.
    fn decode_with_tail(metadata: &[u8]) -> Result<(Self, &[u8])> {
        match metadata.len() {
            n if n > 16 => {
                let ack = Self::decode(&metadata[..16])?;
                Ok((ack, &metadata[16..]))
            }
            _ => Ok((Self::decode(metadata)?, &[])),
        }
    }

    fn decode(metadata: &[u8]) -> Result<Self> {
        let rows = metadata
            .get(..8)
            .and_then(|b| <[u8; 8]>::try_from(b).ok())
            .map(u64::from_le_bytes)
            .ok_or_else(|| {
                FlightError::protocol(format!(
                    "yesno ingest acknowledgement has {} bytes, fewer than the 8 a row count needs",
                    metadata.len()
                ))
            })?;
        let version = match metadata.len() {
            8 => None,
            16 => {
                let v = u64::from_le_bytes(metadata[8..16].try_into().unwrap());
                (v != 0).then_some(v)
            }
            other => {
                return Err(FlightError::protocol(format!(
                    "yesno ingest acknowledgement has {other} bytes, expected 8 or 16"
                )))
            }
        };
        Ok(Ack { rows, version })
    }
}

/// The result of planning a yesno query.
///
/// `total_records` and `ticket.version` describe the same database snapshot.
/// A ticket is not a lease: if the server reclaims that version before
/// [`YesnoClient::fetch`], the returned stream fails with
/// [`tonic::Code::FailedPrecondition`] and the caller must plan again.
#[derive(Clone, Debug)]
pub struct QueryInfo {
    info: FlightInfo,
    ticket: FlightTicket,
    decoded_ticket: Ticket,
    total_records: u64,
}

impl QueryInfo {
    fn try_new(info: FlightInfo) -> Result<Self> {
        let total_records = u64::try_from(info.total_records).map_err(|_| {
            FlightError::protocol(format!(
                "yesno returned a negative total_records value ({})",
                info.total_records
            ))
        })?;
        let [endpoint] = info.endpoint.as_slice() else {
            return Err(FlightError::protocol(format!(
                "yesno returned {} endpoints instead of 1",
                info.endpoint.len()
            )));
        };
        let ticket = endpoint
            .ticket
            .clone()
            .ok_or_else(|| FlightError::protocol("yesno returned no query ticket"))?;
        let decoded_ticket = Ticket::decode(&ticket.ticket)
            .ok_or_else(|| FlightError::protocol("yesno returned a malformed query ticket"))?;
        Ok(Self {
            info,
            ticket,
            decoded_ticket,
            total_records,
        })
    }

    /// The exact number of ordinals in this result.
    pub fn total_records(&self) -> u64 {
        self.total_records
    }

    /// The database version shared by the count and eventual row stream.
    pub fn version(&self) -> u64 {
        self.decoded_ticket.version
    }

    /// The decoded yesno ticket, including its key and prefix bounds.
    pub fn ticket(&self) -> &Ticket {
        &self.decoded_ticket
    }

    /// The opaque Flight ticket bytes, for storage by transaction adapters.
    pub fn ticket_bytes(&self) -> &[u8] {
        self.ticket.ticket.as_ref()
    }

    /// The complete Flight metadata returned by the server.
    pub fn flight_info(&self) -> &FlightInfo {
        &self.info
    }

    /// Consume this value and return its complete Flight metadata.
    pub fn into_flight_info(self) -> FlightInfo {
        self.info
    }
}

/// A query's exact metadata and decoded stream of Arrow record batches.
///
/// This implements [`Stream`] directly. Call [`Self::collect_ordinals`] only
/// when materializing the complete result is appropriate.
#[derive(Debug)]
pub struct QueryStream {
    info: QueryInfo,
    batches: FlightRecordBatchStream,
}

impl QueryStream {
    /// The metadata and versioned ticket that produced this stream.
    pub fn info(&self) -> &QueryInfo {
        &self.info
    }

    /// Consume the stream and return its metadata and raw batch stream.
    pub fn into_parts(self) -> (QueryInfo, FlightRecordBatchStream) {
        (self.info, self.batches)
    }

    /// Materialize every ordinal in this result.
    pub async fn collect_ordinals(mut self) -> Result<Vec<u64>> {
        let capacity = usize::try_from(self.info.total_records()).unwrap_or(0);
        let mut ordinals = Vec::with_capacity(capacity);
        while let Some(batch) = self.batches.try_next().await? {
            let column = batch
                .column_by_name("ordinal")
                .and_then(|column| column.as_any().downcast_ref::<UInt64Array>())
                .ok_or_else(|| {
                    FlightError::protocol("yesno returned no UInt64 `ordinal` column")
                })?;
            if column.null_count() != 0 {
                return Err(FlightError::protocol(
                    "yesno returned nulls in its non-null `ordinal` column",
                ));
            }
            ordinals.extend(column.values().iter().copied());
        }
        let received = u64::try_from(ordinals.len())
            .map_err(|_| FlightError::protocol("ordinal result length does not fit in u64"))?;
        if received != self.info.total_records() {
            return Err(FlightError::protocol(format!(
                "yesno returned {received} ordinals after promising {}",
                self.info.total_records()
            )));
        }
        Ok(ordinals)
    }
}

impl Stream for QueryStream {
    type Item = Result<RecordBatch>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.batches).poll_next(cx)
    }
}

/// A yesno-shaped convenience layer over [`FlightClient`].
#[derive(Debug)]
pub struct YesnoClient<T = Channel> {
    flight: FlightClient<T>,
}

impl YesnoClient<Channel> {
    /// Connect to a Flight endpoint using tonic's default channel settings.
    ///
    /// For TLS or other channel customization, build a [`Channel`] first and
    /// pass it to [`YesnoClient::new`].
    pub async fn connect<D>(dst: D) -> std::result::Result<Self, tonic::transport::Error>
    where
        D: TryInto<Endpoint>,
        D::Error: Into<StdError>,
    {
        let channel = Endpoint::new(dst)?.connect().await?;
        Ok(Self::new(channel))
    }
}

impl<T> YesnoClient<T> {
    /// Wrap an existing Apache Flight client.
    pub fn new_from_inner(flight: FlightClient<T>) -> Self {
        Self { flight }
    }

    /// Access the underlying Apache Flight client.
    pub fn inner(&self) -> &FlightClient<T> {
        &self.flight
    }

    /// Mutably access the underlying client, for example to add auth metadata.
    pub fn inner_mut(&mut self) -> &mut FlightClient<T> {
        &mut self.flight
    }

    /// Consume this wrapper and return the underlying Apache Flight client.
    pub fn into_inner(self) -> FlightClient<T> {
        self.flight
    }
}

impl<T> YesnoClient<T>
where
    T: tonic::client::GrpcService<tonic::body::Body>,
    T::Error: Into<StdError>,
    T::ResponseBody: Body<Data = Bytes> + Send + 'static,
    <T::ResponseBody as Body>::Error: Into<StdError> + Send,
{
    /// Build a yesno client from an existing gRPC transport.
    pub fn new(transport: T) -> Self {
        Self::new_from_inner(FlightClient::new(transport))
    }

    /// Return every populated key in ascending order.
    pub async fn keys(&mut self) -> Result<Vec<u64>> {
        let mut flights = self.flight.list_flights(Vec::new()).await?;
        let mut keys = Vec::new();
        while let Some(info) = flights.try_next().await? {
            let descriptor = info
                .flight_descriptor
                .ok_or_else(|| FlightError::protocol("yesno key listing returned no descriptor"))?;
            let bytes: [u8; 8] = descriptor.cmd.as_ref().try_into().map_err(|_| {
                FlightError::protocol(format!(
                    "yesno key descriptor has {} bytes instead of 8",
                    descriptor.cmd.len()
                ))
            })?;
            keys.push(u64::from_le_bytes(bytes));
        }
        Ok(keys)
    }

    /// Plan a key lookup without fetching any ordinals.
    pub async fn prepare_key(&mut self, key: u64) -> Result<QueryInfo> {
        self.prepare(FlightDescriptor::new_cmd(key.to_le_bytes().to_vec()))
            .await
    }

    /// Plan an expression without fetching any ordinals.
    pub async fn prepare_query(&mut self, expression: &SetExpr) -> Result<QueryInfo> {
        self.prepare(FlightDescriptor::new_cmd(expression.encode()))
            .await
    }

    /// Plan an expression at a caller-selected database version.
    ///
    /// This is strict: a reclaimed or unknown version is returned as a server
    /// error rather than replaced with the current snapshot.
    ///
    /// Strict, but no longer impatient. The server waits briefly for a version
    /// that is merely *not visible yet* — the window a commit's own version sits
    /// in while an earlier commit finishes its fsync — and only then refuses. So
    /// [`Ack::version`] can be passed here directly without the caller having to
    /// retry a `VersionNotVisible` that was only ever about timing. The version
    /// is still honoured **exactly**; the wait does not silently read something
    /// newer.
    pub async fn prepare_query_at(
        &mut self,
        expression: &SetExpr,
        version: u64,
    ) -> Result<QueryInfo> {
        self.prepare_command(&QueryRequest::at(AnyExpr::Set(expression.clone()), version).encode())
            .await
    }

    /// Plan an already-encoded yesno descriptor command.
    ///
    /// This is intended for adapters that persist descriptors opaquely, such as
    /// the PostgreSQL FDW. Prefer [`Self::prepare_key`] or
    /// [`Self::prepare_query`] when constructing a new request.
    pub async fn prepare_command(&mut self, command: &[u8]) -> Result<QueryInfo> {
        self.prepare(FlightDescriptor::new_cmd(command.to_vec()))
            .await
    }

    /// Return a key's exact cardinality without fetching any ordinals.
    pub async fn cardinality(&mut self, key: u64) -> Result<u64> {
        Ok(self.prepare_key(key).await?.total_records())
    }

    /// Return an expression's exact cardinality without fetching any ordinals.
    pub async fn query_cardinality(&mut self, expression: &SetExpr) -> Result<u64> {
        Ok(self.prepare_query(expression).await?.total_records())
    }

    /// Fetch a previously planned query at the version named by its ticket.
    pub async fn fetch(&mut self, query: &QueryInfo) -> Result<FlightRecordBatchStream> {
        self.flight.do_get(query.ticket.clone()).await
    }

    /// Fetch a planned set query as **container payloads** rather than ordinals.
    ///
    /// The stream then carries `containers_schema` -- `{ key, prefix48, kind,
    /// cardinality, payload }` -- where each payload is byte-identical to what the
    /// page store and a `.roaring` file hold, and `yesno_arrow::read_containers`
    /// turns a batch back into containers. A dense chunk is 8 KiB here against
    /// 512 KiB of ordinals, and because roaring has already chosen a representation
    /// per chunk the stream is never worse than either fixed choice.
    ///
    /// **Opt-in, because the consumer needs a decoder.** Requesting this costs
    /// nothing but `yesno-flight`; *reading* it needs `yesno-arrow` or an equivalent
    /// roaring reader, so a server that switched representation on its own -- by
    /// density, say -- would hand container bytes to a client that cannot read them.
    ///
    /// Only sets have a representation choice. On a vector or scalar query the
    /// server ignores this and answers in that sort's own shape, since neither has a
    /// container to ship.
    ///
    /// Note that the `FlightInfo` this query came from advertises the schema of the
    /// ticket the **server** minted, which is the ordinal one; this re-mints the
    /// ticket, so the caller is the authority on what it asked for. The stream
    /// itself is self-consistent -- `do_get` derives its schema from the ticket it
    /// receives.
    pub async fn fetch_containers(&mut self, query: &QueryInfo) -> Result<FlightRecordBatchStream> {
        let t = query
            .ticket()
            .clone()
            .with_wire(crate::ticket::SetWire::Containers);
        self.flight.do_get(FlightTicket::new(t.encode())).await
    }

    /// Fetch a planned set query as a **wholly materialized bitvector** over
    /// `prefix_lo..prefix_hi`, one bit per ordinal position.
    ///
    /// The stream carries a single `Binary` column, one value per chunk of bit-packed
    /// little-endian bits, with the window's base ordinal and the bits each value advances
    /// in the schema metadata. A value is indexed directly -- nothing of Roaring is needed
    /// to read it. Chunks the set does not touch arrive as
    /// all-zero rather than being skipped, so row `n` across the whole stream is
    /// ordinal `( prefix_lo << 16 ) + n` and batch boundaries mean nothing. That is
    /// the easiest thing to consume of the three representations: an Arrow selection
    /// mask, with no roaring decoder, no chunk reassembly and no nested types.
    ///
    /// **The window is an argument rather than inherited from the ticket, because its
    /// size is the whole hazard.** A bitvector costs 8 KiB per chunk whether that
    /// chunk holds one ordinal or 65 535, so it is sized by the window and not by the
    /// cardinality -- and a planned ticket spans the entire key, which is `2^48`
    /// chunks, or two pebibytes of bits. The server refuses that; requiring the
    /// window here means a caller has to have thought about it rather than discover
    /// the refusal.
    ///
    /// `prefix_hi` is exclusive, matching the ticket's own half-open window.
    pub async fn fetch_bitvector(
        &mut self,
        query: &QueryInfo,
        prefix_lo: u64,
        prefix_hi: u64,
    ) -> Result<FlightRecordBatchStream> {
        let mut t = query
            .ticket()
            .clone()
            .with_wire(crate::ticket::SetWire::Bitvector);
        t.prefix_lo = prefix_lo;
        t.prefix_hi = prefix_hi;
        self.flight.do_get(FlightTicket::new(t.encode())).await
    }

    /// Fetch opaque ticket bytes previously returned by this yesno server.
    pub async fn fetch_ticket(
        &mut self,
        ticket: impl Into<Bytes>,
    ) -> Result<FlightRecordBatchStream> {
        self.flight.do_get(FlightTicket::new(ticket)).await
    }

    /// Plan and fetch one key.
    pub async fn get(&mut self, key: u64) -> Result<QueryStream> {
        let info = self.prepare_key(key).await?;
        self.fetch_info(info).await
    }

    /// Plan and fetch one Boolean expression.
    pub async fn query(&mut self, expression: &SetExpr) -> Result<QueryStream> {
        let info = self.prepare_query(expression).await?;
        self.fetch_info(info).await
    }

    /// Insert `(key, ordinal)` pairs, returning the number acknowledged.
    pub async fn insert(&mut self, pairs: impl IntoIterator<Item = (u64, u64)>) -> Result<u64> {
        self.insert_acked(pairs).await.map(|ack| ack.rows)
    }

    /// Remove `(key, ordinal)` pairs, returning the number acknowledged.
    pub async fn remove(&mut self, pairs: impl IntoIterator<Item = (u64, u64)>) -> Result<u64> {
        self.remove_acked(pairs).await.map(|ack| ack.rows)
    }

    /// [`Self::insert`], reporting the **commit version** alongside the count.
    ///
    /// This is the read-your-writes primitive on this surface: pass
    /// [`Ack::version`] to [`Self::prepare_query_at`] and the read is bound to a
    /// database state that contains the write. Without it a client can only
    /// query "now", and "now" on this surface is whatever the watermark had
    /// reached when the request arrived — which is not necessarily its own
    /// commit, because the watermark advances over a consecutive prefix.
    pub async fn insert_acked(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
    ) -> Result<Ack> {
        self.put(pairs, PUT_INSERT).await
    }

    /// [`Self::remove`], reporting the commit version alongside the count.
    pub async fn remove_acked(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
    ) -> Result<Ack> {
        self.put(pairs, PUT_REMOVE).await
    }

    /// Insert all pairs in one Arrow batch and one server-side commit.
    ///
    /// Transaction adapters use this to preserve their flush boundary. General
    /// callers should prefer [`Self::insert`], which bounds batch memory.
    pub async fn insert_batch(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
    ) -> Result<u64> {
        self.insert_batch_acked(pairs).await.map(|ack| ack.rows)
    }

    /// [`Self::insert_batch`], reporting the commit version alongside the count.
    ///
    /// This is the one whose version is unambiguous: one batch is one commit,
    /// so the version names exactly this call's write. The streaming forms commit
    /// per batch and report the **last** version, which is a state containing
    /// every row sent but not a single atomic instant for them.
    pub async fn insert_batch_acked(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
    ) -> Result<Ack> {
        self.put_one_batch(pairs, PUT_INSERT).await
    }

    /// Remove all pairs in one Arrow batch and one server-side commit.
    ///
    /// Transaction adapters use this to preserve their flush boundary. General
    /// callers should prefer [`Self::remove`], which bounds batch memory.
    pub async fn remove_batch(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
    ) -> Result<u64> {
        self.remove_batch_acked(pairs).await.map(|ack| ack.rows)
    }

    /// [`Self::remove_batch`], reporting the commit version alongside the count.
    pub async fn remove_batch_acked(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
    ) -> Result<Ack> {
        self.put_one_batch(pairs, PUT_REMOVE).await
    }

    /// Return the server's typed space and reader counters.
    pub async fn stats(&mut self) -> Result<ServerStats> {
        ServerStats::decode_protobuf(self.action("stats", Vec::new()).await?).map_err(|error| {
            FlightError::protocol(format!("yesno stats returned invalid protobuf: {error}"))
        })
    }

    /// Whether the server advertises every bit in `features`.
    ///
    /// **Check this before sending a mixed batch or a transaction to a server
    /// you did not start.** A server older than these features treats an
    /// unrecognised `do_put` command as *insert*, so a mixed batch's removals
    /// would be applied as insertions with no error anywhere. The bit is
    /// absent from an old server's `ServerStats` and protobuf decodes that as
    /// zero, which is the right answer.
    pub async fn supports(&mut self, features: u64) -> Result<bool> {
        Ok(self.stats().await?.features & features == features)
    }

    /// Open a write transaction.
    ///
    /// Stage with [`Self::stage`] and publish with [`Self::commit_write`].
    /// Nothing staged is visible to any reader until the commit, which
    /// publishes all of it at one version.
    pub async fn begin_write(&mut self) -> Result<WriteTxn> {
        Ok(WriteTxn(
            self.u64_action(ACTION_BEGIN_WRITE, Vec::new()).await?,
        ))
    }

    /// Append operations to an open transaction, returning the rows staged.
    ///
    /// Operations take effect in the order they are staged, across calls, so
    /// `DeleteKey` followed by inserts means replacement. **One stream at a
    /// time per transaction**: the server refuses a concurrent one rather than
    /// interleave two streams into an order the caller cannot predict.
    pub async fn stage(
        &mut self,
        txn: WriteTxn,
        mutations: impl IntoIterator<Item = Mutation>,
    ) -> Result<u64> {
        let mut command = PUT_TXN_PREFIX.to_vec();
        command.extend_from_slice(&txn.0.to_le_bytes());
        let (batches, sent, schema) = mutation_batches(mutations, "stage")?;
        Ok(self
            .put_batches_with(batches, sent, &command, schema)
            .await?
            .rows)
    }

    /// Publish a transaction, returning the one version its work became
    /// visible at.
    ///
    /// **Idempotent per handle.** A retry after a lost response returns the
    /// original version rather than applying the work twice, which is what
    /// lets a change-data-capture pipe resume from an ambiguous failure.
    pub async fn commit_write(&mut self, txn: WriteTxn) -> Result<u64> {
        self.u64_action(ACTION_COMMIT_WRITE, txn.0.to_le_bytes().to_vec())
            .await
    }

    /// Discard a transaction's staged work.
    ///
    /// Aborting one that already committed is an error: a version exists that
    /// says otherwise. Aborting one already gone -- aborted before, or expired
    /// -- succeeds, because the caller's intent already holds.
    pub async fn abort_write(&mut self, txn: WriteTxn) -> Result<()> {
        self.u64_action(ACTION_ABORT_WRITE, txn.0.to_le_bytes().to_vec())
            .await
            .map(|_| ())
    }

    /// Apply mixed operations as **one** commit, without a transaction.
    ///
    /// The one-shot form: everything fits in one request, so there is no
    /// handle to begin, abort or expire. Use [`Self::begin_write`] when the
    /// work spans several requests.
    ///
    /// [`Mutation::InsertIfAbsent`] and [`Mutation::RemoveIfPresent`] rows make
    /// the whole batch conditional. A [`Mutation::TakeFirstAbsent`] row is
    /// refused here, because its chosen ordinals would be lost; use
    /// [`Self::apply_conditional`].
    pub async fn apply(&mut self, mutations: impl IntoIterator<Item = Mutation>) -> Result<Ack> {
        let (batches, sent, schema) = mutation_batches(mutations, "apply")?;
        self.put_batches_with(batches, sent, PUT_APPLY, schema)
            .await
    }

    /// [`Self::apply`] for a batch with conditional rows, reporting what each
    /// [`Mutation::TakeFirstAbsent`] row chose.
    ///
    /// All or nothing: if any conditional row does not hold, nothing is
    /// applied and the call fails `FAILED_PRECONDITION`; [`failed_rows`] names
    /// the rows. Ask [`Self::supports`] for
    /// [`crate::FEATURE_CONDITIONAL_APPLY`] first: an older server refuses the
    /// operation codes as `INVALID_ARGUMENT`.
    pub async fn apply_conditional(
        &mut self,
        mutations: impl IntoIterator<Item = Mutation>,
    ) -> Result<ConditionalAck> {
        let (batches, sent, schema) = mutation_batches(mutations, "")?;
        let (ack, tail) = self
            .put_batches_tail(batches, sent, PUT_APPLY, schema)
            .await?;
        Ok(ConditionalAck {
            ack,
            taken: decode_taken(&tail)?,
        })
    }

    /// Apply container batches atomically: one commit, one version.
    ///
    /// Each row is one chunk's Roaring payload and unions its ordinals into whatever is
    /// there, so this is `insert` in a denser encoding rather than a different operation.
    /// Build the batches with `yesno_arrow::ContainerBatchBuilder`, which emits the same
    /// bytes the page store and a `.roaring` file hold.
    ///
    /// # Why this is worth reaching for
    ///
    /// The pair wire costs one row per **set bit**. On a 64-chunk half-dense page -- 2 097 152
    /// set bits over 512 KiB of actual bitmap -- it is 34 126 004 bytes against 526 948 as
    /// containers, **64.8x less wire**, and the pair form took 1012.8 ms to put where the
    /// payload is half a megabyte ( measured 2026-10-03 ).
    ///
    /// Check [`Self::supports`] with `FEATURE_CONTAINER_PUT` first: a server that predates
    /// this rejects the batch, because `apply` accepts only schemas it knows.
    ///
    /// # The acknowledgement is a checksum of the decode
    ///
    /// `sent` here is the **ordinal** total rather than the row count, matching what the
    /// server reports for the same write on either wire. The existing acknowledgement check
    /// therefore compares the cardinality the client encoded against the cardinality the
    /// server decoded, and refuses a mismatch -- so a payload that decoded to a different
    /// set than it was built from fails the call instead of landing quietly.
    #[cfg(feature = "containers")]
    pub async fn apply_containers(&mut self, batches: Vec<RecordBatch>) -> Result<Ack> {
        let mut sent = 0u64;
        for b in &batches {
            let cards = b
                .column_by_name("cardinality")
                .and_then(|c| c.as_any().downcast_ref::<arrow_array::UInt32Array>())
                .ok_or_else(|| {
                    FlightError::protocol(
                        "a container batch needs a UInt32 `cardinality` column; build it \
                         with yesno_arrow::ContainerBatchBuilder",
                    )
                })?;
            sent += (0..cards.len())
                .map(|i| u64::from(cards.value(i)))
                .sum::<u64>();
        }
        self.put_batches_with(batches, sent, PUT_APPLY, yesno_arrow::containers_schema())
            .await
    }

    /// Atomically remove every ordinal under `key`, returning its commit version.
    pub async fn clear(&mut self, key: u64) -> Result<u64> {
        self.u64_action(ACTION_CLEAR, key.to_le_bytes().to_vec())
            .await
    }

    /// Test one `(key, ordinal)` pair without fetching the key's posting list.
    pub async fn contains(&mut self, key: u64, ordinal: u64) -> Result<bool> {
        let mut body = Vec::with_capacity(16);
        body.extend_from_slice(&key.to_le_bytes());
        body.extend_from_slice(&ordinal.to_le_bytes());
        match self.u64_action(ACTION_CONTAINS, body).await? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(FlightError::protocol(format!(
                "yesno contains returned {value} instead of zero or one"
            ))),
        }
    }

    /// Atomically insert one pair, returning whether the set changed.
    pub async fn insert_one(&mut self, key: u64, ordinal: u64) -> Result<bool> {
        self.bool_pair_action(ACTION_INSERT_ONE, key, ordinal).await
    }

    /// Atomically remove one pair, returning whether the set changed.
    pub async fn remove_one(&mut self, key: u64, ordinal: u64) -> Result<bool> {
        self.bool_pair_action(ACTION_REMOVE_ONE, key, ordinal).await
    }

    async fn prepare(&mut self, descriptor: FlightDescriptor) -> Result<QueryInfo> {
        QueryInfo::try_new(self.flight.get_flight_info(descriptor).await?)
    }

    async fn fetch_info(&mut self, info: QueryInfo) -> Result<QueryStream> {
        let batches = self.fetch(&info).await?;
        Ok(QueryStream { info, batches })
    }

    async fn put(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
        command: &[u8],
    ) -> Result<Ack> {
        let mut batches = Vec::new();
        let mut keys = Vec::with_capacity(BATCH_ROWS);
        let mut ordinals = Vec::with_capacity(BATCH_ROWS);
        let mut sent = 0u64;

        for (key, ordinal) in pairs {
            keys.push(key);
            ordinals.push(ordinal);
            sent += 1;
            if keys.len() == BATCH_ROWS {
                batches.push(pair_batch(&mut keys, &mut ordinals)?);
            }
        }
        if !keys.is_empty() {
            batches.push(pair_batch(&mut keys, &mut ordinals)?);
        }

        self.put_batches(batches, sent, command).await
    }

    async fn put_one_batch(
        &mut self,
        pairs: impl IntoIterator<Item = (u64, u64)>,
        command: &[u8],
    ) -> Result<Ack> {
        let (keys, ordinals): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
        let sent = u64::try_from(keys.len())
            .map_err(|_| FlightError::protocol("pair count does not fit in u64"))?;
        let batches = if keys.is_empty() {
            Vec::new()
        } else {
            vec![RecordBatch::try_new(
                pairs_schema(),
                vec![
                    Arc::new(UInt64Array::new(keys.into(), None)),
                    Arc::new(UInt64Array::new(ordinals.into(), None)),
                ],
            )
            .map_err(FlightError::from)?]
        };
        self.put_batches(batches, sent, command).await
    }

    async fn put_batches(
        &mut self,
        batches: Vec<RecordBatch>,
        sent: u64,
        command: &[u8],
    ) -> Result<Ack> {
        self.put_batches_with(batches, sent, command, pairs_schema())
            .await
    }

    async fn put_batches_with(
        &mut self,
        batches: Vec<RecordBatch>,
        sent: u64,
        command: &[u8],
        schema: arrow_schema::SchemaRef,
    ) -> Result<Ack> {
        let (ack, tail) = self
            .put_batches_tail(batches, sent, command, schema)
            .await?;
        if !tail.is_empty() {
            return Err(FlightError::protocol(format!(
                "yesno ingest acknowledgement has {} bytes, expected 8 or 16",
                16 + tail.len()
            )));
        }
        Ok(ack)
    }

    /// `do_put`, returning the acknowledgement and any take section after it.
    async fn put_batches_tail(
        &mut self,
        batches: Vec<RecordBatch>,
        sent: u64,
        command: &[u8],
        schema: arrow_schema::SchemaRef,
    ) -> Result<(Ack, Vec<u8>)> {
        let descriptor = FlightDescriptor::new_cmd(command.to_vec());
        let input = FlightDataEncoderBuilder::new()
            .with_schema(schema)
            .with_flight_descriptor(Some(descriptor))
            .build(futures::stream::iter(batches.into_iter().map(Ok)));
        let mut acknowledgements = self.flight.do_put(input).await?;
        let mut last = None;
        while let Some(result) = acknowledgements.try_next().await? {
            last = Some(result.app_metadata);
        }
        let metadata =
            last.ok_or_else(|| FlightError::protocol("yesno returned no ingest acknowledgement"))?;
        let (acknowledged, tail) = Ack::decode_with_tail(metadata.as_ref())?;
        if acknowledged.rows != sent {
            return Err(FlightError::protocol(format!(
                "yesno acknowledged {} of {sent} ingest pairs",
                acknowledged.rows
            )));
        }
        Ok((acknowledged, tail.to_vec()))
    }

    async fn u64_action(&mut self, name: &str, request: Vec<u8>) -> Result<u64> {
        let body = self.action(name, request).await?;
        let bytes: [u8; 8] = body.try_into().map_err(|body: Vec<u8>| {
            FlightError::protocol(format!(
                "yesno {name} returned {} bytes instead of 8",
                body.len()
            ))
        })?;
        Ok(u64::from_le_bytes(bytes))
    }

    async fn bool_pair_action(&mut self, name: &str, key: u64, ordinal: u64) -> Result<bool> {
        let mut body = Vec::with_capacity(16);
        body.extend_from_slice(&key.to_le_bytes());
        body.extend_from_slice(&ordinal.to_le_bytes());
        match self.u64_action(name, body).await? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(FlightError::protocol(format!(
                "yesno {name} returned {value} instead of zero or one"
            ))),
        }
    }

    async fn action(&mut self, name: &str, request: Vec<u8>) -> Result<Vec<u8>> {
        let mut chunks = self.flight.do_action(Action::new(name, request)).await?;
        let mut body = Vec::new();
        while let Some(chunk) = chunks.try_next().await? {
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

fn pair_batch(keys: &mut Vec<u64>, ordinals: &mut Vec<u64>) -> Result<RecordBatch> {
    let keys = std::mem::replace(keys, Vec::with_capacity(BATCH_ROWS));
    let ordinals = std::mem::replace(ordinals, Vec::with_capacity(BATCH_ROWS));
    RecordBatch::try_new(
        pairs_schema(),
        vec![
            Arc::new(UInt64Array::new(keys.into(), None)),
            Arc::new(UInt64Array::new(ordinals.into(), None)),
        ],
    )
    .map_err(FlightError::from)
}

#[cfg(test)]
mod tests {
    use super::Ack;

    /// The 8-byte case is the one that matters and is easy to forget: a client
    /// built after 2026-09-12 talking to a server built before it. It must lose
    /// the version, not the call.
    #[test]
    fn an_acknowledgement_decodes_both_the_old_and_the_new_width() {
        let old = 5_000u64.to_le_bytes().to_vec();
        assert_eq!(
            Ack::decode(&old).unwrap(),
            Ack {
                rows: 5_000,
                version: None
            },
            "an 8-byte acknowledgement is an older server, not an error"
        );

        let mut new = 5_000u64.to_le_bytes().to_vec();
        new.extend_from_slice(&42u64.to_le_bytes());
        assert_eq!(
            Ack::decode(&new).unwrap(),
            Ack {
                rows: 5_000,
                version: Some(42)
            }
        );
    }

    /// Version 0 is the empty database and no commit is ever assigned it, so a
    /// zero in the version slot means "committed nothing" and must not be handed
    /// to a caller as a version it can read at — `prepare_query_at( .., 0 )`
    /// would be a different question entirely.
    #[test]
    fn a_zero_version_is_reported_as_absent_rather_than_as_version_zero() {
        let mut empty = 0u64.to_le_bytes().to_vec();
        empty.extend_from_slice(&0u64.to_le_bytes());
        assert_eq!(
            Ack::decode(&empty).unwrap(),
            Ack {
                rows: 0,
                version: None
            }
        );
    }

    /// Widths that are neither are a protocol error, not a silent truncation.
    /// Including 24: a future server that widens this again must be *detected*
    /// by an older client rather than have its extra field ignored.
    #[test]
    fn any_other_width_is_refused() {
        for len in [0usize, 4, 9, 15, 24] {
            let bytes = vec![0u8; len];
            assert!(
                Ack::decode(&bytes).is_err(),
                "a {len}-byte acknowledgement must be refused"
            );
        }
    }
}
