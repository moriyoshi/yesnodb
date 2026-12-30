# yesnodb Python client

`yesnodb` is the typed Python client for the yesnodb Apache Arrow Flight
service. It provides streaming reads, exact cardinality queries, bounded pair
ingest, container-payload ingest, version-pinned query preparation, ordinal-set
literals, packed-view expressions, bearer authentication, and TLS or mutual TLS
configuration.

All public client types and expression builders are exported from
`yesnodb.client`; the top-level `yesnodb` name is a PEP 420 namespace package
and does not re-export them.
Install the project with a PEP 517-compatible installer, then connect to a
running `yesnod`:

```python
from yesnodb.client import And, Client, Key, Literal

with Client("http://127.0.0.1:50051") as client:
    client.insert([(42, 1), (42, 5)])
    expression = And(Key(42), Literal(5, 1, 5))
    assert client.query(expression).collect_ordinals() == [1, 5]
```

## Conditional writes

Use `Mutation.insert_if_absent` and `Mutation.remove_if_present` with
`apply`, `apply_conditional` or `stage`. A take needs `apply_conditional` so
the caller receives the chosen ordinals. The example reserves two free
ordinals under key 42 and records them under key 43 in the same commit.

```python
from yesnodb.client import FEATURE_CONDITIONAL_APPLY, Client, Mutation, PreconditionError

with Client("http://127.0.0.1:50051") as client:
    if client.supports(FEATURE_CONDITIONAL_APPLY):
        try:
            result = client.apply_conditional([
                Mutation.insert_if_absent(44, 10),
                Mutation.take_first_absent(42, 0, 99, 2, also=43),
            ])
        except PreconditionError as error:
            print("Nothing applied. Failed rows", error.rows)
        else:
            print(result.ack.version, result.taken[0].ordinals)
```

Conditions see the state before the batch. Each take selects the lowest
available ordinals in its inclusive range, skipping inserts and prior
selections under that key in the batch. Both `Taken.row` and the indices
in `PreconditionError.rows` count all input rows from zero, across record
batches. For staged writes the conditions run at `commit_write`.

A client created with `Client(endpoint)` captures the binary failure trailer
automatically. If you wrap a PyArrow client with `Client.from_flight_client`,
import `ConditionalMiddleware` from `yesnodb.client` and pass
`middleware=[ConditionalMiddleware()]` to `pyarrow.flight.connect` when
creating it. Without the middleware, failures propagate as PyArrow exceptions.

The mutation methods buffer each call's encoded Arrow batches in memory.
A generator that fails after several batches therefore sends no partial
write. For large inputs, use several bounded `stage` calls in one transaction
when you need point conditions only.

## Writing whole sets

The pair wire costs one row per ordinal. `insert_containers` costs one row per
65 536-ordinal chunk, carrying the Roaring-spec payload the page store itself
holds, which the server measured at 64.8x less wire on a half-dense page:

```python
from yesnodb.client import FEATURE_CONTAINER_PUT, Client

with Client("http://127.0.0.1:50051") as client:
    if client.supports(FEATURE_CONTAINER_PUT):
        client.insert_containers([(42, range(0, 1_000_000, 3))])
    else:
        client.insert((42, o) for o in range(0, 1_000_000, 3))
```

One commit for the whole call, like `apply`: every chunk becomes visible at the
single version the ack reports, however many batches the sets were split
across. Container rows union into what is already under the key; there is no
removal form, because the write wire reuses the read side's schema unchanged
and that schema has no operation column. Remove with `Mutation.remove_range`
instead.
A caller that already holds containers -- restoring a dump, forwarding a
foreign Roaring file -- builds batches with `ContainerBatchBuilder` and sends
them through `apply_containers`.

Run `./gate.sh` from this directory for formatting, linting, strict typing,
live-server interoperability tests, and wheel construction.
