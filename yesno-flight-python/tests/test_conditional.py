"""Conditional mutation wire checks and live atomicity against yesnod."""

from __future__ import annotations

import struct
from collections.abc import Callable
from itertools import chain, repeat

import pyarrow as pa
import pyarrow.flight as flight
import pytest

from yesnodb.client import (
    BATCH_ROWS,
    FEATURE_CONDITIONAL_APPLY,
    OP_INSERT_IF_ABSENT,
    OP_REMOVE_IF_PRESENT,
    OP_TAKE_FIRST_ABSENT,
    Ack,
    Client,
    ConditionalAck,
    ConditionalMiddleware,
    Mutation,
    PreconditionError,
    ProtocolError,
    Taken,
)


def test_validate_conditional_rows_even_without_a_factory() -> None:
    for op in (OP_INSERT_IF_ABSENT, OP_REMOVE_IF_PRESENT):
        with pytest.raises(ValueError, match="point operation"):
            Mutation(5, 1, 2, op)
        with pytest.raises(ValueError, match="only a take"):
            Mutation(5, 1, 1, op, also=3)
    for count in (None, 0, -1, 1 << 32):
        with pytest.raises(ValueError):
            Mutation(5, 1, 2, OP_TAKE_FIRST_ABSENT, count=count)
    with pytest.raises(ValueError):
        Mutation.take_first_absent(5, 1, 2, 1, also=1 << 64)
    with pytest.raises(ValueError):
        Mutation.take_first_absent(5, 1, (1 << 64) - 1, 1)


def test_conditional_ack_checks_row_count_and_every_byte_of_the_tail() -> None:
    header = struct.pack("<QQ", 4, 18)
    raw = header + struct.pack("<IIQQIIQ", 1, 2, 5, 9, 3, 1, (1 << 64) - 2)
    expected = {1: 2, 3: 1}
    assert ConditionalAck._decode(raw, expected) == ConditionalAck(
        Ack(4, 18), (Taken(1, (5, 9)), Taken(3, ((1 << 64) - 2,)))
    )
    for n in range(len(raw)):
        with pytest.raises(ProtocolError):
            ConditionalAck._decode(raw[:n], expected)
    with pytest.raises(ProtocolError):
        ConditionalAck._decode(raw + b"x", expected)
    for wrong in ({2: 2, 3: 1}, {1: 1, 3: 1}, {}):
        with pytest.raises(ProtocolError):
            ConditionalAck._decode(raw, wrong)


@pytest.mark.integration
def test_conditions_are_atomic_and_report_failed_rows(
    server_factory: Callable[..., object],
) -> None:
    with Client(server_factory().endpoint) as client:
        assert client.supports(FEATURE_CONDITIONAL_APPLY)
        seed = client.insert_batch_acked([(1, 3), (1, 5)])
        with pytest.raises(PreconditionError) as failure:
            client.apply(
                [
                    Mutation.insert_if_absent(1, 3),
                    Mutation.insert_if_absent(1, 4),
                    Mutation.insert(2, 1),
                    Mutation.remove_if_present(1, 4),
                ]
            )
        # Even the earlier conditional insert cannot satisfy the last row.
        assert failure.value.rows == (0, 3)
        assert client.get(1).collect_ordinals() == [3, 5]
        assert client.cardinality(2) == 0

        ack = client.apply_conditional(
            [
                Mutation.remove_if_present(1, 5),
                Mutation.take_first_absent(1, 0, 9, 5, also=0),
                Mutation.take_first_absent(2, 10, 13, 2),
            ]
        )
        assert ack.ack == Ack(3, seed.version + 1)
        assert ack.taken == (Taken(1, (0, 1, 2, 4, 6)), Taken(2, (10, 11)))
        assert client.get(0).collect_ordinals() == [0, 1, 2, 4, 6]
        assert client.get(1).collect_ordinals() == [0, 1, 2, 3, 4, 6]
        assert client.get(2).collect_ordinals() == [10, 11]
        with pytest.raises(PreconditionError) as failure:
            client.apply_conditional([Mutation.take_first_absent(2, 10, 13, 3)])
        assert failure.value.rows == (0,)
        assert client.get(2).collect_ordinals() == [10, 11]


@pytest.mark.integration
def test_conditional_staging_and_trailer_isolation(server_factory: Callable[..., object]) -> None:
    endpoint = server_factory().endpoint
    raw = flight.connect(
        endpoint.replace("http://", "grpc://"), middleware=[ConditionalMiddleware()]
    )
    with Client.from_flight_client(raw) as client:
        txn = client.begin_write()
        assert client.stage(txn, [Mutation.insert_if_absent(7, 3)]) == 1
        assert client.cardinality(7) == 0
        client.commit_write(txn)
        txn = client.begin_write()
        client.stage(txn, [Mutation.remove_if_present(7, 3)])
        client.stage(txn, [Mutation.insert_if_absent(7, 3)])
        with pytest.raises(PreconditionError) as failure:
            client.commit_write(txn)
        assert failure.value.rows == (1,)
        # A failed commit consumed its handle. Reusing it fails without
        # the conditional trailer, even immediately after a failed condition.
        with pytest.raises(pa.ArrowException):
            client.commit_write(txn)
        assert client.get(7).collect_ordinals() == [3]


@pytest.mark.integration
def test_take_after_a_batch_boundary(server_factory: Callable[..., object]) -> None:
    with Client(server_factory().endpoint) as client:

        def rows():
            return chain(
                repeat(Mutation.insert(1, 7), BATCH_ROWS),
                [Mutation.take_first_absent(2, 5, 6, 1)],
            )

        # Closing a PyArrow writer after a local exception used to commit
        # its first batch. A late take must leave no prefix on either path.
        with pytest.raises(ValueError, match="apply_conditional"):
            client.apply(rows())
        assert client.cardinality(1) == 0
        txn = client.begin_write()
        with pytest.raises(ValueError, match="apply_conditional"):
            client.stage(txn, rows())
        client.stage(txn, [Mutation.insert(3, 11)])
        client.commit_write(txn)
        assert client.cardinality(1) == 0
        assert client.cardinality(3) == 1
        ack = client.apply_conditional(rows())
        assert ack.ack.rows == BATCH_ROWS + 1
        assert ack.taken == (Taken(BATCH_ROWS, (5,)),)
        assert client.get(1).collect_ordinals() == [7]
        assert client.get(2).collect_ordinals() == [5]


@pytest.mark.integration
def test_take_in_the_final_chunk(server_factory: Callable[..., object]) -> None:
    key = (1 << 64) - 1
    hi = key - 1
    with Client(server_factory().endpoint) as client:
        client.apply([Mutation.insert_if_absent(key, hi - 2)])
        result = client.apply_conditional([Mutation.take_first_absent(key, hi - 2, hi, 2, also=0)])
        assert result.taken == (Taken(0, (hi - 1, hi)),)
        assert client.get(0).collect_ordinals() == [hi - 1, hi]
        with pytest.raises(PreconditionError) as failure:
            client.apply_conditional([Mutation.take_first_absent(key, hi, hi, 1)])
        assert failure.value.rows == (0,)
        assert client.get(key).collect_ordinals() == [hi - 2, hi - 1, hi]
