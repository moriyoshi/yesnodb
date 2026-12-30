# yesnodb Arrow Flight client for Java

`yesno-flight-client` is a synchronous Java 17 client for yesnodb's Arrow
Flight v1 service. Its public packages are under `dev.yesnodb.client`.

The client covers:

- key, Boolean, and ordinal-set literal planning with an exact cardinality;
- snapshot-versioned ticket decoding and reusable plan/fetch calls;
- streamed UInt64 ordinal batches, with an explicit materializing helper;
- bounded bulk insert and removal, plus one-batch commit helpers;
- populated-key listing; and
- the `stats` action.

The artifact is not published yet. Build it from this directory with Gradle:

```console
./gradlew build
```

Apache Arrow's Netty memory backend needs this JVM option on Java 17 and later:

```text
--add-opens=java.base/java.nio=ALL-UNNAMED
```

## Where this client is tested against a real server

`./gradlew build` runs the unit tests, and their server is a **fake**. That is
enough for encoding and decoding and not enough for the wire: the fake once
minted its ticket from the client's own `QueryTicket.HEADER_LENGTH`, so when
the Flight ticket header widened from 40 to 48 bytes this module stayed green
while the Go and Python clients failed every integration test.

The live half lives in the repository's end-to-end image. The `liveCheck`
source set holds `LiveDaemonCheck`, a `main` that drives this client against a
real `yesnod` and prints what it observed; `scripts/gate-java.sh` starts the
daemon, runs it, and checks every observation in Python. Changing this client's
behaviour on the wire -- a status code, a refusal, a schema -- means changing
what that gate expects.

```console
./gradlew liveCheckInstall   # stage the check and its runtime classpath
./scripts/gate-java.sh       # from the repository root; Docker is the only prerequisite
```

## Query and ingest

```java
import dev.yesnodb.client.OrdinalPair;
import dev.yesnodb.client.QueryStream;
import dev.yesnodb.client.SetExpression;
import dev.yesnodb.client.YesnoClient;
import java.util.List;
import org.apache.arrow.flight.Location;

Location location = Location.forGrpcInsecure("127.0.0.1", 50051);
try (YesnoClient client = YesnoClient.connect(location)) {
  client.insert(List.of(new OrdinalPair(42, 10), new OrdinalPair(42, 11)));

  SetExpression expression = SetExpression.and(
      SetExpression.key(42),
      SetExpression.literal(11, 10, 11));

  long exactCount = client.queryCardinality(expression);
  long snapshotVersion;
  try (QueryStream result = client.query(expression)) {
    snapshotVersion = result.info().version();
    List<Long> ordinals = result.collectOrdinals();
    if (ordinals.size() != exactCount) {
      throw new AssertionError("the client also enforces this count");
    }
  }

  // Strictly re-plan the same expression at a retained snapshot version.
  client.prepareQueryAt(expression, snapshotVersion);
}
```

`QueryStream.next()` and `QueryStream.root()` expose batches without
materializing the result. A query ticket is not a lease: if the server has
reclaimed its version, plan the query again before retrying the fetch.

## Conditional writes

Check `ServerStats.FEATURE_CONDITIONAL_APPLY` before using conditions. An
`insertIfAbsent` or `removeIfPresent` checks the state before the batch.
If any condition fails, the whole batch fails, including ordinary writes.
Use `applyConditional` to receive the choices made by a take.

```java
import dev.yesnodb.client.Mutation;
import dev.yesnodb.client.ServerStats;
import org.apache.arrow.flight.FlightRuntimeException;

if (client.supports(ServerStats.FEATURE_CONDITIONAL_APPLY)) {
  try {
    var result = client.applyConditional(List.of(
        Mutation.insertIfAbsent(90, 1),
        Mutation.takeFirstAbsentInto(42, 0, 99, 2, 43)));
    List<Long> choices = result.taken().get(1L);
    long version = result.ack().version();
  } catch (FlightRuntimeException refusal) {
    List<Long> rows = YesnoClient.failedRows(refusal);
    if (rows.isEmpty()) {
      throw refusal;
    }
    System.out.println(rows);
  }
}
```

The second row takes the two lowest free ordinals in the inclusive range
and inserts them under both keys 42 and 43. Explicit inserts in the batch
also reserve ordinals. Use `takeFirstAbsent` to omit the mirror key.
Both the choices and the failed rows use zero-based indices across the entire
call. Arrow Java maps failed preconditions to `INVALID_ARGUMENT`, so
`failedRows` reads the binary trailer to distinguish a condition failure.

`apply` and `stage` accept point conditions and reject takes because they
cannot report choices. Staged conditions are checked at `commitWrite`.
Each mixed write call collects its input before sending any Arrow batches,
so a late invalid row cannot leave a partial write on the server.

## Writing whole sets

The pair wire costs one row per ordinal. `applyContainers` costs one row per
65,536-ordinal chunk, carrying the Roaring-spec payload the page store itself
holds, which the server measured at 64.8x less wire on a half-dense page:

```java
import dev.yesnodb.client.ContainerChunk;
import dev.yesnodb.client.ServerStats;

long[] ordinals = new long[333_334];
for (int index = 0; index < ordinals.length; index++) {
  ordinals[index] = 3L * index;
}
if (client.supports(ServerStats.FEATURE_CONTAINER_PUT)) {
  client.applyContainers(ContainerChunk.ofOrdinals(42, ordinals));
} else {
  List<OrdinalPair> pairs = new ArrayList<>();
  for (long ordinal : ordinals) {
    pairs.add(new OrdinalPair(42, ordinal));
  }
  client.insertBatch(pairs);
}
```

One commit for the whole call, like `apply`: every chunk becomes visible at the
single version the acknowledgement reports, however many batches the chunks
were split across. The acknowledgement counts ordinals, not chunks. Container
rows union into what is already under the key; there is no removal form,
because the write wire reuses the read side's schema unchanged and that schema
has no operation column. Remove with `Mutation.removeRange` instead.

`ContainerChunk.ofBitmap` and `insertContainers( key, bitmap )` take a 32-bit
`RoaringBitmap`. The payloads come from this client's own encoder, not from
the bitmap's internal containers, and `ContainerChunk.encode` builds one chunk
from its sorted 16-bit values. Each chunk takes the smallest of the three
layouts, which is not always the one the server would pick, and the server
normalizes what it receives.

## RoaringBitmap interoperability

Queries whose ordinals fit the unsigned 32-bit domain can be materialized
directly as `org.roaringbitmap.RoaringBitmap` values. The conversion is
loss-checked; it throws rather than truncate if any ordinal exceeds `2^32 - 1`.

```java
RoaringBitmap bitmap = client.getRoaringBitmap(42);
client.insert(43, bitmap);
client.removeBatch(43, RoaringBitmap.bitmapOf(1, 3));
```

This is in-memory interoperability with the Java 32-bit `RoaringBitmap`. The
incompatible serialized `Roaring64NavigableMap` format is deliberately not
accepted; use ordinary 64-bit query streaming for ordinals outside the 32-bit
domain.

## Unsigned 64-bit values

Java has no primitive unsigned 64-bit type. Keys, ordinals, versions, strides,
and counters therefore use the raw bits of a `long`; negative Java values are
valid unsigned values. `UnsignedLongs` converts at decimal-string and
`BigInteger` boundaries:

```java
long maximum = UnsignedLongs.parse("18446744073709551615");
assert maximum == -1L;
assert UnsignedLongs.toString(maximum).equals("18446744073709551615");
```

The maximum unsigned value is a valid key but is reserved as the exclusive
ordinal-universe bound, so it must not be ingested as an ordinal.

## Custom Flight transport

For TLS, client certificates, middleware, or other Flight configuration, build
an Apache Arrow `FlightClient` yourself and wrap it:

```java
try (RootAllocator allocator = new RootAllocator()) {
  FlightClient flight = FlightClient.builder(allocator, location)
      .trustedCertificates(certificateInputStream)
      .build();
  try (YesnoClient client = new YesnoClient(allocator, flight)) {
    // The wrapper owns flight; allocator remains caller-owned.
  }
}
```

Every operation also accepts Arrow `CallOption` values, including header and
timeout options.
