"""A typed yesnodb client over :mod:`pyarrow.flight`."""

from __future__ import annotations

import os
import struct
from collections.abc import Callable, Iterable, Iterator
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass
from pathlib import Path
from typing import Any, TypeAlias

import pyarrow as pa
import pyarrow.compute as pc
import pyarrow.flight as flight

from .containers import CONTAINERS_SCHEMA, container_batches
from .errors import PreconditionError, ProtocolError
from .expression import ORDINAL_LIMIT, QueryRequest, SetExpr, _u32, _u64
from .ticket import Ticket

BATCH_ROWS = 8192
ORDINAL_SCHEMA = pa.schema([pa.field("ordinal", pa.uint64(), nullable=False)])
PAIR_SCHEMA = pa.schema(
    [
        pa.field("key", pa.uint64(), nullable=False),
        pa.field("ordinal", pa.uint64(), nullable=False),
    ]
)
MUTATIONS_SCHEMA = pa.schema(
    [
        pa.field("key", pa.uint64(), nullable=False),
        pa.field("lo", pa.uint64(), nullable=False),
        pa.field("hi", pa.uint64(), nullable=False),
        pa.field("op", pa.uint8(), nullable=False),
    ]
)

_TAKE_SCHEMA = MUTATIONS_SCHEMA.append(pa.field("count", pa.uint64())).append(
    pa.field("also", pa.uint64())
)

#: Row operations carried by :data:`MUTATIONS_SCHEMA`. These numbers go on the
#: wire and are never reordered.
OP_INSERT = 0
OP_REMOVE = 1
OP_INSERT_RANGE = 2
OP_REMOVE_RANGE = 3
OP_DELETE_KEY = 4
OP_INSERT_IF_ABSENT = 5
OP_REMOVE_IF_PRESENT = 6
OP_TAKE_FIRST_ABSENT = 7

#: Capability bits reported by :attr:`ServerStats.features`.
#:
#: A server predating the field reports zero, because protobuf decodes an
#: absent field as its default. Check before sending a new ``do_put`` command:
#: an older server treats an unrecognised command as insert, which turns a
#: mixed batch's removals into insertions with no error anywhere.
FEATURE_MIXED_PUT = 1 << 0
FEATURE_WRITE_TRANSACTIONS = 1 << 1
#: Container payloads on the write wire, 64.8x less than one row per set bit.
#:
#: Ask before :meth:`YesnoClient.insert_containers` or
#: :meth:`YesnoClient.apply_containers`. A server predating the wire reads a
#: container batch as the mutation schema it was expecting and refuses it, so an
#: unchecked call fails rather than misapplying -- but it fails per batch, after
#: some have already committed.
FEATURE_CONTAINER_PUT = 1 << 2
#: Conditional operations in an apply: insert-if-absent, remove-if-present and
#: take-first-absent, all or nothing across the batch.
#:
#: Check before sending conditional rows with apply, apply_conditional or stage.
FEATURE_CONDITIONAL_APPLY = 1 << 3

TokenProvider: TypeAlias = str | Callable[[], str]
PemSource: TypeAlias = bytes | bytearray | memoryview | str | os.PathLike[str]


class _FailureHeaders(flight.ClientMiddleware):  # type: ignore[misc]
    """PyArrow reports FAILED_PRECONDITION as ArrowInvalid. Keep the binary trailer."""

    trailer: bytes | None = None

    def received_headers(self, headers: dict[str, list[bytes]]) -> None:
        rows = headers.get("yesno-failed-rows-bin")
        if rows and len(rows) == 1 and isinstance(rows[0], bytes):
            self.trailer = rows[0]


_failure_headers: ContextVar[_FailureHeaders | None] = ContextVar("failure_headers", default=None)


class ConditionalMiddleware(flight.ClientMiddlewareFactory):  # type: ignore[misc]
    """Install on externally built Flight clients for typed conditional failures.

    Client(endpoint) installs this automatically. PyArrow invokes start_call
    on the calling thread, so concurrent requests have separate captures.
    """

    def start_call(self, info: flight.CallInfo) -> _FailureHeaders | None:
        return _failure_headers.get()


@contextmanager
def _conditional_errors() -> Iterator[None]:
    capture = _FailureHeaders()
    token = _failure_headers.set(capture)
    try:
        yield
    except pa.ArrowException as error:
        raw = capture.trailer
        if not raw:
            raise
        if len(raw) % 4:
            raise ProtocolError("malformed conditional failure trailer") from error
        raise PreconditionError(tuple(row for (row,) in struct.iter_unpack("<I", raw))) from error
    finally:
        _failure_headers.reset(token)


def _read_pem(source: PemSource | None, *, name: str) -> bytes | None:
    if source is None:
        return None
    if isinstance(source, (bytes, bytearray, memoryview)):
        return bytes(source)
    try:
        return Path(source).read_bytes()
    except OSError as error:
        raise ValueError(f"cannot read {name} from {source!s}: {error}") from error


@dataclass(frozen=True, slots=True)
class TLSConfig:
    """TLS trust and optional mutual-authentication material."""

    root_certificates: bytes | None = None
    client_certificate: bytes | None = None
    client_key: bytes | None = None
    server_name: str | None = None
    disable_server_verification: bool = False

    def __post_init__(self) -> None:
        if (self.client_certificate is None) != (self.client_key is None):
            raise ValueError("client_certificate and client_key must be supplied together")
        if self.server_name is not None and not self.server_name:
            raise ValueError("server_name must not be empty")

    @classmethod
    def from_files(
        cls,
        *,
        root_certificates: PemSource | None = None,
        client_certificate: PemSource | None = None,
        client_key: PemSource | None = None,
        server_name: str | None = None,
        disable_server_verification: bool = False,
    ) -> TLSConfig:
        """Read PEM material immediately and return an immutable configuration."""

        return cls(
            root_certificates=_read_pem(root_certificates, name="root certificates"),
            client_certificate=_read_pem(client_certificate, name="client certificate"),
            client_key=_read_pem(client_key, name="client key"),
            server_name=server_name,
            disable_server_verification=disable_server_verification,
        )

    def connection_arguments(self) -> dict[str, Any]:
        arguments: dict[str, Any] = {}
        if self.root_certificates is not None:
            arguments["tls_root_certs"] = self.root_certificates
        if self.client_certificate is not None:
            arguments["cert_chain"] = self.client_certificate
            arguments["private_key"] = self.client_key
        if self.server_name is not None:
            arguments["override_hostname"] = self.server_name
        if self.disable_server_verification:
            arguments["disable_server_verification"] = True
        return arguments


def _protobuf_varint(body: bytes, offset: int) -> tuple[int, int]:
    value = 0
    for shift in range(0, 70, 7):
        if offset >= len(body):
            raise ProtocolError("yesnodb stats returned truncated protobuf")
        byte = body[offset]
        offset += 1
        if shift == 63 and byte > 1:
            raise ProtocolError("yesnodb stats protobuf contains an overflowing varint")
        value |= (byte & 0x7F) << shift
        if byte < 0x80:
            return value, offset
    raise ProtocolError("yesnodb stats protobuf contains an overflowing varint")


@dataclass(frozen=True, slots=True)
class ServerStats:
    """Space and reader counters returned by the ``stats`` action."""

    allocated_bytes: int
    deferred_bytes: int
    wal_bytes: int
    live_readers: int
    shards: int
    #: Capability bits; zero from a server predating the field.
    features: int = 0

    @classmethod
    def from_protobuf(cls, body: bytes) -> ServerStats:
        values = [0, 0, 0, 0, 0, 0]
        offset = 0
        while offset < len(body):
            tag, offset = _protobuf_varint(body, offset)
            field_number = tag >> 3
            wire_type = tag & 7
            if field_number == 0:
                raise ProtocolError("yesnodb stats protobuf contains field number zero")

            if 1 <= field_number <= len(values):
                if wire_type != 0:
                    raise ProtocolError(
                        f"yesnodb stats protobuf field {field_number} is not a uint64"
                    )
                values[field_number - 1], offset = _protobuf_varint(body, offset)
                continue

            if wire_type == 0:
                _, offset = _protobuf_varint(body, offset)
            elif wire_type == 1:
                offset += 8
            elif wire_type == 2:
                size, offset = _protobuf_varint(body, offset)
                offset += size
            elif wire_type == 5:
                offset += 4
            else:
                raise ProtocolError(
                    f"yesnodb stats protobuf contains unsupported wire type {wire_type}"
                )
            if offset > len(body):
                raise ProtocolError("yesnodb stats returned truncated protobuf")

        return cls(*values)


@dataclass(frozen=True, slots=True)
class WriteTxn:
    """An open write transaction, named by the handle the server returned."""

    handle: int


@dataclass(frozen=True, slots=True)
class Mutation:
    """One row of :data:`MUTATIONS_SCHEMA`.

    Build these with the classmethods rather than by hand: a single-ordinal
    operation is a range whose bounds are equal, and getting that wrong is not
    something the wire can detect.
    """

    key: int
    lo: int
    hi: int
    op: int
    count: int | None = None
    also: int | None = None

    def __post_init__(self) -> None:
        """Reject everything the server rejects, on every construction path.

        The factory methods below cannot be the only check: this is a
        dataclass, so ``Mutation( key, lo, hi, op )`` reaches the wire too.
        Validating here means a malformed mutation fails before a round trip
        and a partially staged transaction, which is what the Go and Java
        clients do.
        """

        _u64(self.key, name="key")
        if self.op == OP_TAKE_FIRST_ABSENT:
            _range(self.key, self.lo, self.hi)
            if self.count is None or _u32(self.count, name="count") == 0:
                raise ValueError("a take requires a positive count")
            if self.also is not None:
                _u64(self.also, name="also")
            return
        if self.count is not None or self.also is not None:
            raise ValueError("only a take can carry count or also")
        if self.op == OP_DELETE_KEY:
            # Carries no ordinals, and the server refuses a whole-key delete
            # that carries bounds rather than ignoring them.
            if self.lo != 0 or self.hi != 0:
                raise ValueError(
                    f"delete of key {self.key} carries bounds "
                    f"{self.lo}..={self.hi}; it names no range"
                )
            return
        points = (OP_INSERT, OP_REMOVE, OP_INSERT_IF_ABSENT, OP_REMOVE_IF_PRESENT)
        if self.op not in (*points, OP_INSERT_RANGE, OP_REMOVE_RANGE):
            raise ValueError(f"unknown mutation op {self.op}")
        _range(self.key, self.lo, self.hi)
        if self.op in points and self.lo != self.hi:
            # A point operation is a range whose bounds are equal. Sending one
            # with hi != lo is a transposed argument, not a range.
            raise ValueError(
                f"point operation on key {self.key} has lo {self.lo} and hi "
                f"{self.hi}; set hi == lo, or use the range operation"
            )

    @classmethod
    def insert(cls, key: int, ordinal: int) -> Mutation:
        key, ordinal = _pair((key, ordinal))
        return cls(key, ordinal, ordinal, OP_INSERT)

    @classmethod
    def remove(cls, key: int, ordinal: int) -> Mutation:
        key, ordinal = _pair((key, ordinal))
        return cls(key, ordinal, ordinal, OP_REMOVE)

    @classmethod
    def insert_if_absent(cls, key: int, ordinal: int) -> Mutation:
        """Insert only if the ordinal was absent before the batch."""
        return cls(key, ordinal, ordinal, OP_INSERT_IF_ABSENT)

    @classmethod
    def remove_if_present(cls, key: int, ordinal: int) -> Mutation:
        """Remove only if the ordinal was present before the batch."""
        return cls(key, ordinal, ordinal, OP_REMOVE_IF_PRESENT)

    @classmethod
    def take_first_absent(
        cls, key: int, lo: int, hi: int, count: int, *, also: int | None = None
    ) -> Mutation:
        """Take the lowest count free ordinals in [lo, hi], optionally copying them to also."""
        return cls(key, lo, hi, OP_TAKE_FIRST_ABSENT, count, also)

    @classmethod
    def insert_range(cls, key: int, lo: int, hi: int) -> Mutation:
        return cls(*_range(key, lo, hi), OP_INSERT_RANGE)

    @classmethod
    def remove_range(cls, key: int, lo: int, hi: int) -> Mutation:
        return cls(*_range(key, lo, hi), OP_REMOVE_RANGE)

    @classmethod
    def delete_key(cls, key: int) -> Mutation:
        """Drop every ordinal under ``key``."""

        return cls(_u64(key, name="key"), 0, 0, OP_DELETE_KEY)


@dataclass(frozen=True, slots=True)
class Ack:
    """What the server acknowledged for one ingest call.

    The version is optional, and the reason is wire compatibility: ``DoPut``'s
    ``app_metadata`` carried **8 bytes** -- the row count alone -- until
    2026-09-12, and a server that predates the change still sends 8.  Decoding
    accepts both widths and reports ``None`` for the short form, so a new client
    against an old server loses the version rather than the call.

    A version of ``0`` never occurs: version 0 is the empty database and no
    commit is assigned it, so a server that committed nothing also reports
    ``None``.
    """

    rows: int
    """Pairs the server accepted and committed."""

    version: int | None
    """The database version at which those rows are present, when reported."""

    @classmethod
    def _decode(cls, raw: bytes) -> Ack:
        if len(raw) not in (8, 16):
            raise ProtocolError(
                f"yesnodb ingest acknowledgement has {len(raw)} bytes, expected 8 or 16"
            )
        rows = struct.unpack_from("<Q", raw, 0)[0]
        version: int | None = None
        if len(raw) == 16:
            reported = struct.unpack_from("<Q", raw, 8)[0]
            version = reported or None
        return cls(rows=rows, version=version)


@dataclass(frozen=True, slots=True)
class Taken:
    """The ordinals chosen for one take, indexed across all input rows from zero."""

    row: int
    ordinals: tuple[int, ...]


@dataclass(frozen=True, slots=True)
class ConditionalAck:
    """A single commit acknowledgement and the choices for every take row."""

    ack: Ack
    taken: tuple[Taken, ...]

    @classmethod
    def _decode(cls, raw: bytes, expected: dict[int, int]) -> ConditionalAck:
        ack = Ack._decode(raw[:16] if expected else raw)
        offset = 16
        taken = []
        for index, size in expected.items():
            if len(raw) - offset < 8:
                raise ProtocolError("missing or truncated take header")
            row, count = struct.unpack_from("<II", raw, offset)
            offset += 8
            if row != index or count != size:
                raise ProtocolError("take row or count does not match the request")
            if len(raw) - offset < count * 8:
                raise ProtocolError("truncated take ordinals")
            ordinals = struct.unpack_from(f"<{count}Q", raw, offset)
            taken.append(Taken(row, ordinals))
            offset += count * 8
        if len(raw) > offset:
            raise ProtocolError("unexpected trailing take data")
        return cls(ack, tuple(taken))


@dataclass(frozen=True, slots=True)
class QueryInfo:
    """Exact query metadata and the versioned ticket that produced it."""

    total_records: int
    ticket: Ticket
    ticket_bytes: bytes
    flight_info: flight.FlightInfo

    @property
    def version(self) -> int:
        return self.ticket.version


class QueryStream(Iterator[pa.RecordBatch]):
    """A query's metadata and incrementally decoded Arrow batches."""

    def __init__(self, info: QueryInfo, reader: flight.FlightStreamReader) -> None:
        self.info = info
        self.reader = reader
        self._received = 0
        self._finished = False

    def __iter__(self) -> QueryStream:
        return self

    def __next__(self) -> pa.RecordBatch:
        if self._finished:
            raise StopIteration
        try:
            chunk = self.reader.read_chunk()
        except StopIteration:
            self._finished = True
            if self._received != self.info.total_records:
                raise ProtocolError(
                    f"yesnodb returned {self._received} ordinals after promising "
                    f"{self.info.total_records}"
                ) from None
            raise
        batch = chunk.data
        if batch is None:
            raise ProtocolError("yesnodb returned a metadata-only chunk in an ordinal stream")
        _check_ordinal_batch(batch)
        self._received += batch.num_rows
        return batch

    def read_table(self) -> pa.Table:
        """Materialize all remaining record batches as one Arrow table."""

        return pa.Table.from_batches(list(self), schema=ORDINAL_SCHEMA)

    def collect_ordinals(self) -> list[int]:
        """Materialize every remaining ordinal as Python integers."""

        ordinals: list[int] = []
        for batch in self:
            ordinals.extend(batch.column(0).to_pylist())
        return ordinals

    def cancel(self) -> None:
        """Cancel the underlying Flight read."""

        self.reader.cancel()


class Client:
    """A yesnodb-shaped convenience layer over a PyArrow Flight client.

    The API is synchronous because PyArrow's Flight bindings are synchronous.
    Applications with an async event loop should execute calls in a worker
    thread rather than assuming the C++ client cooperates with that loop.
    """

    def __init__(
        self,
        endpoint: str | flight.Location,
        *,
        token: TokenProvider | None = None,
        minimum_term: int | None = None,
        timeout: float | None = None,
        tls: TLSConfig | None = None,
        headers: Iterable[tuple[str, str]] = (),
        write_size_limit_bytes: int | None = None,
    ) -> None:
        if minimum_term is not None:
            if isinstance(minimum_term, bool) or not isinstance(minimum_term, int):
                raise TypeError("minimum_term must be an integer")
            if not 0 <= minimum_term <= (1 << 32) - 1:
                raise ValueError("minimum_term must fit in u32")
        if timeout is not None and timeout <= 0:
            raise ValueError("timeout must be positive")
        self._token = token
        self._minimum_term = minimum_term
        self._timeout = timeout
        self._headers = tuple(headers)
        for name, value in self._headers:
            _check_header(name, value)

        location = _flight_location(endpoint)
        connection_arguments = tls.connection_arguments() if tls is not None else {}
        if write_size_limit_bytes is not None:
            if write_size_limit_bytes <= 0:
                raise ValueError("write_size_limit_bytes must be positive")
            connection_arguments["write_size_limit_bytes"] = write_size_limit_bytes
        self._flight = flight.connect(
            location, middleware=[ConditionalMiddleware()], **connection_arguments
        )

    @classmethod
    def from_flight_client(
        cls,
        client: flight.FlightClient,
        *,
        token: TokenProvider | None = None,
        minimum_term: int | None = None,
        timeout: float | None = None,
        headers: Iterable[tuple[str, str]] = (),
    ) -> Client:
        """Wrap an already configured Flight client.

        Include ConditionalMiddleware() in its middleware list to receive
        PreconditionError. Otherwise PyArrow propagates its native error.
        """

        instance = cls.__new__(cls)
        instance._flight = client
        instance._token = token
        instance._minimum_term = minimum_term
        instance._timeout = timeout
        instance._headers = tuple(headers)
        return instance

    @property
    def flight_client(self) -> flight.FlightClient:
        """The underlying PyArrow client for non-yesnodb Flight operations."""

        return self._flight

    def __enter__(self) -> Client:
        return self

    def __exit__(self, *_error: object) -> None:
        self.close()

    def close(self) -> None:
        self._flight.close()

    def keys(self) -> list[int]:
        """Return every populated key in ascending order."""

        keys: list[int] = []
        for info in self._flight.list_flights(b"", self._call_options()):
            descriptor = info.descriptor
            command = bytes(descriptor.command)
            if len(command) != 8:
                raise ProtocolError(f"yesnodb key descriptor has {len(command)} bytes instead of 8")
            keys.append(struct.unpack("<Q", command)[0])
        return keys

    def prepare_key(self, key: int) -> QueryInfo:
        key = _u64(key, name="key")
        return self.prepare_command(struct.pack("<Q", key))

    def prepare_query(self, expression: SetExpr) -> QueryInfo:
        if not isinstance(expression, SetExpr):
            raise TypeError("expression must be a SetExpr")
        return self.prepare_command(expression.encode())

    def prepare_query_at(self, expression: SetExpr, version: int) -> QueryInfo:
        """Plan an expression at exactly ``version``, failing if it is unavailable."""

        return self.prepare_command(QueryRequest.at(expression, version).encode())

    def prepare_command(self, command: bytes | bytearray | memoryview) -> QueryInfo:
        descriptor = flight.FlightDescriptor.for_command(bytes(command))
        info = self._flight.get_flight_info(descriptor, self._call_options())
        return _query_info(info)

    def cardinality(self, key: int) -> int:
        return self.prepare_key(key).total_records

    def query_cardinality(self, expression: SetExpr) -> int:
        return self.prepare_query(expression).total_records

    def fetch(self, query: QueryInfo) -> flight.FlightStreamReader:
        if not isinstance(query, QueryInfo):
            raise TypeError("query must be a QueryInfo")
        return self.fetch_ticket(query.ticket_bytes)

    def fetch_ticket(self, ticket: bytes | bytearray | memoryview) -> flight.FlightStreamReader:
        return self._flight.do_get(flight.Ticket(bytes(ticket)), self._call_options())

    def get(self, key: int) -> QueryStream:
        info = self.prepare_key(key)
        return QueryStream(info, self.fetch(info))

    def query(self, expression: SetExpr) -> QueryStream:
        info = self.prepare_query(expression)
        return QueryStream(info, self.fetch(info))

    def insert(self, pairs: Iterable[tuple[int, int]]) -> int:
        return self._put_pairs(pairs, b"insert", one_batch=False)

    def remove(self, pairs: Iterable[tuple[int, int]]) -> int:
        return self._put_pairs(pairs, b"remove", one_batch=False)

    def insert_batch(self, pairs: Iterable[tuple[int, int]]) -> int:
        """Insert all pairs in one Arrow batch and one server-side commit."""

        return self._put_pairs(pairs, b"insert", one_batch=True)

    def remove_batch(self, pairs: Iterable[tuple[int, int]]) -> int:
        """Remove all pairs in one Arrow batch and one server-side commit."""

        return self._put_pairs(pairs, b"remove", one_batch=True)

    def insert_acked(self, pairs: Iterable[tuple[int, int]]) -> Ack:
        """:meth:`insert`, reporting the commit version alongside the count."""

        return self._put_pairs_acked(pairs, b"insert", one_batch=False)

    def remove_acked(self, pairs: Iterable[tuple[int, int]]) -> Ack:
        """:meth:`remove`, reporting the commit version alongside the count."""

        return self._put_pairs_acked(pairs, b"remove", one_batch=False)

    def insert_batch_acked(self, pairs: Iterable[tuple[int, int]]) -> Ack:
        """:meth:`insert_batch`, reporting the commit version alongside the count.

        This is the read-your-writes primitive: pass :attr:`Ack.version` to
        :meth:`prepare_query_at` and the read is bound to a database state that
        contains the write.  One batch is one commit, so the version names
        exactly this call's write -- unlike the streaming forms, which commit per
        batch and report the last version.
        """

        return self._put_pairs_acked(pairs, b"insert", one_batch=True)

    def remove_batch_acked(self, pairs: Iterable[tuple[int, int]]) -> Ack:
        """:meth:`remove_batch`, reporting the commit version alongside the count."""

        return self._put_pairs_acked(pairs, b"remove", one_batch=True)

    def insert_batches(self, batches: Iterable[pa.RecordBatch]) -> int:
        """Insert caller-bounded batches, one commit per batch."""

        return self._put_batches(batches, b"insert")

    def remove_batches(self, batches: Iterable[pa.RecordBatch]) -> int:
        """Remove caller-bounded batches, one commit per batch."""

        return self._put_batches(batches, b"remove")

    def stats(self) -> ServerStats:
        return ServerStats.from_protobuf(self._action("stats"))

    def supports(self, features: int) -> bool:
        """Whether the server implements every bit in ``features``.

        Ask before sending :meth:`apply` or opening a write transaction. A
        server predating the capability field reports zero and treats an
        unrecognised ``do_put`` command as insert, so an unchecked mixed batch
        would have its removals applied as insertions with no error anywhere.
        """

        features = _u64(features, name="features")
        return self.stats().features & features == features

    def apply(self, mutations: Iterable[Mutation]) -> Ack:
        """Apply mixed operations as **one** commit.

        Every batch of the stream accumulates into a single write batch that
        commits once at end of stream, so the returned version is the single
        instant at which every row became visible. Operations apply in the
        order given, which is what lets a change-data feed replay a
        delete-then-reinsert of one key without the two reordering.

        This is the difference from :meth:`insert`, which commits per record
        batch and can only report the last of several versions.

        Point conditions are evaluated before the batch. Use
        :meth:`apply_conditional` for takes. Both methods buffer the encoded
        batches before sending them so a late validation error sends nothing.
        """

        return self._put_mutations(b"apply", mutations).ack

    def apply_conditional(self, mutations: Iterable[Mutation]) -> ConditionalAck:
        """Commit once and report the ordinals chosen by every take.

        Check FEATURE_CONDITIONAL_APPLY first. Conditions refer to the
        pre-batch state. A failed condition rejects the whole call and
        raises PreconditionError with the zero-based failed rows.
        """
        return self._put_mutations(b"apply", mutations, allow_takes=True)

    def insert_containers(self, sets: Iterable[tuple[int, Iterable[int]]]) -> Ack:
        """Insert whole sets as **container payloads**, in one commit.

        One row per 65 536-ordinal chunk instead of one per set bit: the server
        measured 64.8x less wire on a half-dense page, and a dense chunk is
        8 KiB here against 512 KiB of ordinals. The payload is the Roaring-spec
        bytes the page store itself holds, so nothing re-encodes on arrival.

        Container rows **union** into what is already under the key. There is no
        removal form -- see :mod:`yesnodb.client.containers`.

        Check :data:`FEATURE_CONTAINER_PUT` first. Ordinals need not arrive
        sorted and a key may repeat, though a repeated key costs a second row
        for every chunk it touches twice.

        **One commit for the whole call**, like :meth:`apply` and unlike
        :meth:`insert`: every chunk becomes visible at the single version the
        ack reports, however many batches the sets were split across.
        """

        return self.apply_containers(container_batches(sets))

    def apply_containers(self, batches: Iterable[pa.RecordBatch]) -> Ack:
        """Insert caller-built container batches, in one commit.

        For a caller holding containers already -- a dump being restored, a
        page of a foreign Roaring file -- rather than ordinals to encode. Build
        the batches with :class:`~yesnodb.client.ContainerBatchBuilder`, whose
        schema this checks before sending: a batch the server reads as the
        mutation wire instead is refused here, before a stream is opened.

        The server accumulates every batch of an ``apply`` into one write batch
        and commits at end of stream, so the version in the ack names the
        single instant at which all of them became visible. An error anywhere
        in the stream therefore discards the whole call rather than leaving
        earlier batches committed.
        """

        return self._put_containers(b"apply", batches)

    def begin_write(self) -> WriteTxn:
        """Open a write transaction spanning several calls."""

        body = self._action("begin_write")
        if len(body) != 8:
            raise ProtocolError(f"yesnodb begin_write returned {len(body)} bytes instead of 8")
        return WriteTxn(int.from_bytes(body, "little"))

    def stage(self, txn: WriteTxn, mutations: Iterable[Mutation]) -> int:
        """Stage mutations into ``txn``, returning the rows accepted.

        Staged rows are invisible to readers until :meth:`commit_write`.
        Point conditions are checked at commit. Takes require
        :meth:`apply_conditional`. Each stage buffers its encoded batches
        before sending the first one.

        A staging error is fatal to the whole transaction. Mutations are sent
        in batches, and a failure in a later batch leaves earlier ones staged
        with no way to withdraw them, so the server poisons the transaction:
        :meth:`commit_write` will refuse it and :meth:`abort_write` is the only
        way out. Do not retry a failed stage in place. A mutation this client
        can reject never reaches the server, so it costs nothing.
        """

        command = b"txn:" + _txn_handle(txn).to_bytes(8, "little")
        return self._put_mutations(command, mutations).ack.rows

    def commit_write(self, txn: WriteTxn) -> int:
        """Publish everything staged in ``txn``, returning its version.

        Idempotent **within one live service, and only there**. The server
        remembers a bounded number of recent outcomes in memory, so a prompt
        retry after a lost response returns the original version rather than
        committing twice. A restart loses every outcome and later traffic
        evicts older ones, so this does not cover the case a change-data pipe
        has to survive: losing the response and then finding the server
        restarted. Such a caller cannot learn the version its transaction
        committed at. Handles do not recur, so replaying the old one fails
        closed rather than resolving a different transaction, but failing
        closed is not recovering.
        """

        with _conditional_errors():
            body = self._action("commit_write", _txn_handle(txn).to_bytes(8, "little"))
        if len(body) != 8:
            raise ProtocolError(f"yesnodb commit_write returned {len(body)} bytes instead of 8")
        return int.from_bytes(body, "little")

    def abort_write(self, txn: WriteTxn) -> None:
        """Discard everything staged in ``txn``.

        Aborting a transaction the server no longer knows about succeeds: it
        was already aborted or it expired, and either way the caller's intent
        -- that none of it is visible -- already holds. Aborting one that
        committed is an error, because a version exists that says otherwise.
        """

        self._action("abort_write", _txn_handle(txn).to_bytes(8, "little"))

    def clear(self, key: int) -> int:
        """Atomically remove every ordinal under one key."""

        key = _u64(key, name="key")
        body = self._action("clear", key.to_bytes(8, "little"))
        if len(body) != 8:
            raise ProtocolError(f"yesnodb clear returned {len(body)} bytes instead of 8")
        return int.from_bytes(body, "little")

    def _call_options(self) -> flight.FlightCallOptions:
        headers = list(self._headers)
        if self._token is not None:
            token = self._token() if callable(self._token) else self._token
            if not isinstance(token, str) or not token:
                raise ValueError("token provider must return a non-empty string")
            _check_header("authorization", f"Bearer {token}")
            headers.append(("authorization", f"Bearer {token}"))
        if self._minimum_term is not None:
            headers.append(("yesno-expect-term", str(self._minimum_term)))
        encoded = [(name.encode("ascii"), value.encode("ascii")) for name, value in headers]
        return flight.FlightCallOptions(timeout=self._timeout, headers=encoded)

    def _put_pairs(
        self,
        pairs: Iterable[tuple[int, int]],
        command: bytes,
        *,
        one_batch: bool,
    ) -> int:
        if one_batch:
            keys: list[int] = []
            ordinals: list[int] = []
            for pair in pairs:
                key, ordinal = _pair(pair)
                keys.append(key)
                ordinals.append(ordinal)
            batches: Iterable[pa.RecordBatch] = [_pair_batch(keys, ordinals)] if keys else []
        else:
            batches = _pair_batches(pairs)
        return self._put_batches(batches, command)

    def _put_pairs_acked(
        self,
        pairs: Iterable[tuple[int, int]],
        command: bytes,
        *,
        one_batch: bool,
    ) -> Ack:
        if one_batch:
            keys: list[int] = []
            ordinals: list[int] = []
            for pair in pairs:
                key, ordinal = _pair(pair)
                keys.append(key)
                ordinals.append(ordinal)
            batches: Iterable[pa.RecordBatch] = [_pair_batch(keys, ordinals)] if keys else []
        else:
            batches = _pair_batches(pairs)
        return self._put_batches_acked(batches, command)

    def _put_mutations(
        self, command: bytes, mutations: Iterable[Mutation], *, allow_takes: bool = False
    ) -> ConditionalAck:
        # PyArrow closes a partially written stream as a successful end of
        # input, even after a local error. Encode before opening DoPut so
        # a late invalid row cannot commit or stage an earlier prefix.
        takes: dict[int, int] = {}
        batches = list(_mutation_batches(mutations, takes, allow_takes))
        if allow_takes and not takes:
            batches = [batch.select(MUTATIONS_SCHEMA.names) for batch in batches]
        schema = _TAKE_SCHEMA if takes else MUTATIONS_SCHEMA
        descriptor = flight.FlightDescriptor.for_command(command)
        options = self._call_options()
        acknowledged: ConditionalAck | None = None
        with _conditional_errors():
            writer, acknowledgements = self._flight.do_put(descriptor, schema, options)
            try:
                for batch in batches:
                    writer.write_batch(batch)
                writer.done_writing()
                while True:
                    metadata = acknowledgements.read()
                    if metadata is None:
                        break
                    acknowledged = ConditionalAck._decode(bytes(metadata), takes)
            finally:
                # PyArrow reports some server-side DoPut failures only here.
                writer.close()

        if acknowledged is None:
            raise ProtocolError("yesnodb returned no ingest acknowledgement")
        sent = sum(batch.num_rows for batch in batches)
        if acknowledged.ack.rows != sent:
            raise ProtocolError(f"yesnodb acknowledged {acknowledged.ack.rows} of {sent} mutations")
        return acknowledged

    def _put_batches(self, batches: Iterable[pa.RecordBatch], command: bytes) -> int:
        return self._put_batches_acked(batches, command).rows

    def _put_batches_acked(self, batches: Iterable[pa.RecordBatch], command: bytes) -> Ack:
        descriptor = flight.FlightDescriptor.for_command(command)
        writer, acknowledgements = self._flight.do_put(
            descriptor, PAIR_SCHEMA, self._call_options()
        )
        sent = 0
        acknowledged: Ack | None = None
        try:
            for batch in batches:
                _check_pair_batch(batch)
                writer.write_batch(batch)
                sent += batch.num_rows
            writer.done_writing()

            while True:
                metadata = acknowledgements.read()
                if metadata is None:
                    break
                acknowledged = Ack._decode(bytes(metadata))
        finally:
            # PyArrow reports some server-side DoPut failures only here.
            writer.close()

        if acknowledged is None:
            raise ProtocolError("yesnodb returned no ingest acknowledgement")
        if acknowledged.rows != sent:
            raise ProtocolError(f"yesnodb acknowledged {acknowledged.rows} of {sent} ingest pairs")
        return acknowledged

    def _put_containers(self, command: bytes, batches: Iterable[pa.RecordBatch]) -> Ack:
        descriptor = flight.FlightDescriptor.for_command(command)
        writer, acknowledgements = self._flight.do_put(
            descriptor, CONTAINERS_SCHEMA, self._call_options()
        )
        # **Cardinality, not rows.** The server acknowledges the ordinals it
        # applied, and a container row carries up to 65 536 of them. Comparing
        # batch rows here would make every successful call look short.
        sent = 0
        acknowledged: Ack | None = None
        try:
            for batch in batches:
                _check_container_batch(batch)
                writer.write_batch(batch)
                sent += _container_cardinality(batch)
            writer.done_writing()

            while True:
                metadata = acknowledgements.read()
                if metadata is None:
                    break
                acknowledged = Ack._decode(bytes(metadata))
        finally:
            # PyArrow reports some server-side DoPut failures only here.
            writer.close()

        if acknowledged is None:
            raise ProtocolError("yesnodb returned no ingest acknowledgement")
        if acknowledged.rows != sent:
            raise ProtocolError(
                f"yesnodb acknowledged {acknowledged.rows} of {sent} container ordinals"
            )
        return acknowledged

    def _action(self, name: str, request: bytes = b"") -> bytes:
        body = bytearray()
        for result in self._flight.do_action(flight.Action(name, request), self._call_options()):
            body.extend(result.body)
        return bytes(body)


def _flight_location(endpoint: str | flight.Location) -> str | flight.Location:
    if not isinstance(endpoint, str):
        return endpoint
    if endpoint.startswith("http://"):
        return "grpc://" + endpoint.removeprefix("http://")
    if endpoint.startswith("https://"):
        return "grpc+tls://" + endpoint.removeprefix("https://")
    return endpoint


def _check_header(name: str, value: str) -> None:
    if not isinstance(name, str) or not isinstance(value, str):
        raise TypeError("Flight headers must contain strings")
    if not name or any(character in name for character in "\r\n"):
        raise ValueError("Flight header names must be non-empty single lines")
    if any(character in value for character in "\r\n"):
        raise ValueError(f"Flight header {name!r} must fit on one line")
    try:
        name.encode("ascii")
        value.encode("ascii")
    except UnicodeEncodeError as error:
        raise ValueError(f"Flight header {name!r} must contain ASCII only") from error


def _query_info(info: flight.FlightInfo) -> QueryInfo:
    total_records = info.total_records
    if isinstance(total_records, bool) or not isinstance(total_records, int) or total_records < 0:
        raise ProtocolError(f"yesnodb returned invalid total_records {total_records!r}")
    endpoints = info.endpoints
    if len(endpoints) != 1:
        raise ProtocolError(f"yesnodb returned {len(endpoints)} endpoints instead of 1")
    endpoint = endpoints[0]
    if endpoint.ticket is None:
        raise ProtocolError("yesnodb returned no query ticket")
    ticket_bytes = bytes(endpoint.ticket.ticket)
    try:
        ticket = Ticket.decode(ticket_bytes)
    except ValueError as error:
        raise ProtocolError(f"yesnodb returned a malformed query ticket: {error}") from error
    if not info.schema.equals(ORDINAL_SCHEMA, check_metadata=False):
        raise ProtocolError(f"yesnodb returned the wrong query schema: {info.schema}")
    return QueryInfo(total_records, ticket, ticket_bytes, info)


def _check_ordinal_batch(batch: pa.RecordBatch) -> None:
    if not batch.schema.equals(ORDINAL_SCHEMA, check_metadata=False):
        raise ProtocolError(f"yesnodb returned the wrong ordinal batch schema: {batch.schema}")
    if batch.column(0).null_count != 0:
        raise ProtocolError("yesnodb returned nulls in its non-null ordinal column")


def _pair(value: object) -> tuple[int, int]:
    if not isinstance(value, tuple) or len(value) != 2:
        raise TypeError("each pair must be a two-element tuple")
    key = _u64(value[0], name="key")
    ordinal = _u64(value[1], name="ordinal")
    if ordinal == ORDINAL_LIMIT:
        raise ValueError("u64::MAX is reserved and cannot be stored as an ordinal")
    return key, ordinal


def _pair_batch(keys: list[int], ordinals: list[int]) -> pa.RecordBatch:
    return pa.record_batch(
        [
            pa.array(keys, type=pa.uint64()),
            pa.array(ordinals, type=pa.uint64()),
        ],
        schema=PAIR_SCHEMA,
    )


def _pair_batches(pairs: Iterable[tuple[int, int]]) -> Iterator[pa.RecordBatch]:
    keys: list[int] = []
    ordinals: list[int] = []
    for pair in pairs:
        key, ordinal = _pair(pair)
        keys.append(key)
        ordinals.append(ordinal)
        if len(keys) == BATCH_ROWS:
            yield _pair_batch(keys, ordinals)
            keys = []
            ordinals = []
    if keys:
        yield _pair_batch(keys, ordinals)


def _range(key: int, lo: int, hi: int) -> tuple[int, int, int]:
    key = _u64(key, name="key")
    lo = _u64(lo, name="lo")
    hi = _u64(hi, name="hi")
    if lo == ORDINAL_LIMIT or hi == ORDINAL_LIMIT:
        raise ValueError("u64::MAX is reserved and cannot be stored as an ordinal")
    if lo > hi:
        raise ValueError(f"range lower bound {lo} is above upper bound {hi}")
    return key, lo, hi


def _txn_handle(txn: WriteTxn) -> int:
    if not isinstance(txn, WriteTxn):
        raise TypeError("expected a WriteTxn from begin_write()")
    return _u64(txn.handle, name="transaction handle")


def _mutation_batches(
    mutations: Iterable[Mutation], takes: dict[int, int], allow_takes: bool
) -> Iterator[pa.RecordBatch]:
    rows: list[Mutation] = []
    for index, mutation in enumerate(mutations):
        if not isinstance(mutation, Mutation):
            raise TypeError("mutations must be Mutation values")
        if mutation.count is not None:
            if not allow_takes:
                raise ValueError("take_first_absent requires apply_conditional")
            takes[index] = mutation.count
        rows.append(mutation)
        if len(rows) == BATCH_ROWS:
            yield _mutation_batch(rows, allow_takes)
            rows = []
    if rows:
        yield _mutation_batch(rows, allow_takes)


def _mutation_batch(rows: list[Mutation], allow_takes: bool) -> pa.RecordBatch:
    columns = [
        pa.array([row.key for row in rows], type=pa.uint64()),
        pa.array([row.lo for row in rows], type=pa.uint64()),
        pa.array([row.hi for row in rows], type=pa.uint64()),
        pa.array([row.op for row in rows], type=pa.uint8()),
    ]
    if allow_takes:
        columns.append(pa.array([row.count for row in rows], type=pa.uint64()))
        columns.append(pa.array([row.also for row in rows], type=pa.uint64()))
    return pa.record_batch(columns, schema=_TAKE_SCHEMA if allow_takes else MUTATIONS_SCHEMA)


def _check_container_batch(batch: pa.RecordBatch) -> None:
    if not isinstance(batch, pa.RecordBatch):
        raise TypeError("batches must contain pyarrow.RecordBatch values")
    # Exact, because the server picks the wire *by* the schema: a batch that
    # misses by a field name or an integer width is read as the mutation
    # schema, which it also does not match, and refused as that instead.
    if not batch.schema.equals(CONTAINERS_SCHEMA, check_metadata=False):
        raise ValueError(f"container batch has the wrong schema: {batch.schema}")
    if any(batch.column(i).null_count for i in range(batch.num_columns)):
        raise ValueError("container batches must not contain nulls")


def _container_cardinality(batch: pa.RecordBatch) -> int:
    total = pc.sum(batch.column(3)).as_py()
    return 0 if total is None else int(total)


def _check_pair_batch(batch: pa.RecordBatch) -> None:
    if not isinstance(batch, pa.RecordBatch):
        raise TypeError("batches must contain pyarrow.RecordBatch values")
    if not batch.schema.equals(PAIR_SCHEMA, check_metadata=False):
        raise ValueError(f"pair batch has the wrong schema: {batch.schema}")
    if batch.column(0).null_count or batch.column(1).null_count:
        raise ValueError("pair batches must not contain nulls")
    ordinals = batch.column(1)
    if (
        len(ordinals)
        and pc.any(pc.equal(ordinals, pa.scalar(ORDINAL_LIMIT, type=pa.uint64()))).as_py()
    ):
        raise ValueError("u64::MAX is reserved and cannot be stored as an ordinal")
