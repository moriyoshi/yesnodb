package dev.yesnodb.client;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.NavigableSet;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentSkipListSet;
import org.apache.arrow.flight.Action;
import org.apache.arrow.flight.CallStatus;
import org.apache.arrow.flight.Criteria;
import org.apache.arrow.flight.ErrorFlightMetadata;
import org.apache.arrow.flight.FlightDescriptor;
import org.apache.arrow.flight.FlightEndpoint;
import org.apache.arrow.flight.FlightInfo;
import org.apache.arrow.flight.FlightProducer;
import org.apache.arrow.flight.FlightServer;
import org.apache.arrow.flight.FlightStream;
import org.apache.arrow.flight.Location;
import org.apache.arrow.flight.NoOpFlightProducer;
import org.apache.arrow.flight.PutResult;
import org.apache.arrow.flight.Result;
import org.apache.arrow.flight.Ticket;
import org.apache.arrow.memory.ArrowBuf;
import org.apache.arrow.memory.BufferAllocator;
import org.apache.arrow.memory.RootAllocator;
import org.apache.arrow.vector.UInt1Vector;
import org.apache.arrow.vector.UInt4Vector;
import org.apache.arrow.vector.UInt8Vector;
import org.apache.arrow.vector.VarBinaryVector;
import org.apache.arrow.vector.VectorSchemaRoot;
import org.apache.arrow.vector.types.pojo.ArrowType;
import org.apache.arrow.vector.types.pojo.Field;
import org.apache.arrow.vector.types.pojo.FieldType;
import org.apache.arrow.vector.types.pojo.Schema;
import org.junit.jupiter.api.Test;
import org.roaringbitmap.RoaringBitmap;

class YesnoClientTest {
  @Test
  // FlightServer.close exposes InterruptedException; the test deliberately owns it here.
  @SuppressWarnings("try")
  void clientCoversPlanningFetchingMutationsAndActions() throws Exception {
    try (RootAllocator allocator = new RootAllocator()) {
      TestProducer producer = new TestProducer(allocator);
      producer.values.computeIfAbsent(42L, ignored -> newSet()).addAll(List.of(1L, 3L));

      Location listen = Location.forGrpcInsecure("127.0.0.1", 0);
      try (FlightServer server = FlightServer.builder(allocator, listen, producer).build().start();
          YesnoClient client = YesnoClient.connect(allocator, server.getLocation())) {
        assertEquals(List.of(42L), client.keys());
        assertEquals(2, client.cardinality(42));

        QueryInfo planned = client.prepareKey(42);
        assertEquals(2, planned.totalRecords());
        assertEquals(9, planned.version());
        assertEquals(42, planned.ticket().key());

        try (QueryStream query = client.get(42)) {
          assertEquals(List.of(1L, 3L), query.collectOrdinals());
        }

        SetExpression expression =
            SetExpression.and(SetExpression.key(42), SetExpression.range(0, 10));
        assertEquals(2, client.queryCardinality(expression));
        assertEquals(expression, producer.lastExpression);
        assertEquals(2, client.prepareQueryAt(expression, 9).totalRecords());
        assertEquals(QueryRequest.at(expression, 9), producer.lastRequest);

        SetExpression literal =
            SetExpression.and(SetExpression.key(42), SetExpression.literal(3, 1, 3));
        assertEquals(2, client.queryCardinality(literal));
        assertEquals(literal, producer.lastExpression);

        assertEquals(
            2, client.insert(List.of(new OrdinalPair(42, 5), new OrdinalPair(7, Long.MIN_VALUE))));
        assertEquals(1, client.removeBatch(List.of(new OrdinalPair(42, 1))));
        try (QueryStream query = client.get(42)) {
          assertEquals(List.of(3L, 5L), query.collectOrdinals());
        }
        assertEquals(List.of(7L, 42L), client.keys());

        RoaringBitmap bitmap = RoaringBitmap.bitmapOf(0, Integer.MIN_VALUE, -1);
        assertEquals(3, client.insert(8, bitmap));
        assertEquals(bitmap, client.getRoaringBitmap(8));
        assertEquals(1, client.removeBatch(8, RoaringBitmap.bitmapOf(-1)));
        assertEquals(RoaringBitmap.bitmapOf(0, Integer.MIN_VALUE), client.getRoaringBitmap(8));
        assertEquals(RoaringBitmap.bitmapOf(3, 5), client.queryRoaringBitmap(expression));

        client.insert(List.of(new OrdinalPair(9, 1L << 32)));
        assertThrows(ArithmeticException.class, () -> client.getRoaringBitmap(9));

        assertEquals(new ServerStats(1024, 64, 128, 2, 4, 3), client.stats());
        assertTrue(
            client.supports(
                ServerStats.FEATURE_MIXED_PUT | ServerStats.FEATURE_WRITE_TRANSACTIONS));
        // A server predating the field reports zero, because protobuf decodes
        // an absent field as its default.
        assertFalse(
            new ServerStats(1024, 64, 128, 2, 4, 0).supports(ServerStats.FEATURE_MIXED_PUT));

        // The commit version the server reports, which is what makes a
        // read-your-writes read expressible: it is passed to prepareQueryAt.
        YesnoClient.IngestAck acked =
            client.insertBatchAcked(List.of(new OrdinalPair(11, 1), new OrdinalPair(11, 2)));
        assertEquals(2, acked.rows());
        assertTrue(acked.version() > 0, "a current server must report a commit version");
        long first = acked.version();
        assertTrue(
            client.insertBatchAcked(List.of(new OrdinalPair(11, 3))).version() > first,
            "a later commit must report a later version");

        // The compatibility path, and the reason this switch exists: a server
        // predating the version field sends 8 bytes, and the client must lose the
        // version rather than the call.
        producer.legacyAcknowledgementWidth = true;
        YesnoClient.IngestAck legacy =
            client.insertBatchAcked(List.of(new OrdinalPair(12, 1)));
        assertEquals(1, legacy.rows());
        assertEquals(0, legacy.version(), "an 8-byte acknowledgement reports no version");
        assertEquals(1, client.insert(List.of(new OrdinalPair(12, 2))));
      }
    }
  }

  private static NavigableSet<Long> newSet() {
    return new ConcurrentSkipListSet<>(Long::compareUnsigned);
  }

  private static final class TestProducer extends NoOpFlightProducer {
    private static final long VERSION = 9;
    private static final Field ORDINAL_FIELD =
        new Field("ordinal", FieldType.notNullable(new ArrowType.Int(64, false)), null);
    private static final Schema ORDINAL_SCHEMA = new Schema(List.of(ORDINAL_FIELD));
    private final BufferAllocator allocator;
    private final Map<Long, NavigableSet<Long>> values = new ConcurrentHashMap<>();
    private volatile SetExpression lastExpression;
    private volatile QueryRequest lastRequest;

    private TestProducer(BufferAllocator allocator) {
      this.allocator = allocator;
    }

    @Override
    public void listFlights(
        FlightProducer.CallContext context,
        Criteria criteria,
        FlightProducer.StreamListener<FlightInfo> listener) {
      values.keySet().stream()
          .sorted(Long::compareUnsigned)
          .map(this::infoForKey)
          .forEach(listener::onNext);
      listener.onCompleted();
    }

    @Override
    public FlightInfo getFlightInfo(
        FlightProducer.CallContext context, FlightDescriptor descriptor) {
      byte[] command = descriptor.getCommand();
      long key;
      if (command.length == Long.BYTES) {
        key = littleEndianLong(command);
        lastExpression = null;
        lastRequest = null;
      } else if (QueryRequest.looksLikeRequest(command)) {
        QueryRequest request = QueryRequest.decode(command);
        key = 42;
        lastExpression = request.expression();
        lastRequest = request;
      } else {
        lastExpression = SetExpression.decode(command);
        lastRequest = null;
        key = 42;
      }
      return info(descriptor, key, values.getOrDefault(key, newSet()).size());
    }

    @Override
    public void getStream(
        FlightProducer.CallContext context,
        Ticket ticket,
        FlightProducer.ServerStreamListener listener) {
      long key = ByteBuffer.wrap(ticket.getBytes()).order(ByteOrder.LITTLE_ENDIAN).getLong(8);
      List<Long> ordinals = new ArrayList<>(values.getOrDefault(key, newSet()));
      try (VectorSchemaRoot root = VectorSchemaRoot.of(new UInt8Vector(ORDINAL_FIELD, allocator))) {
        UInt8Vector vector = (UInt8Vector) root.getVector("ordinal");
        vector.allocateNew(ordinals.size());
        for (int index = 0; index < ordinals.size(); index++) {
          vector.set(index, ordinals.get(index));
        }
        vector.setValueCount(ordinals.size());
        root.setRowCount(ordinals.size());
        listener.start(root);
        if (!ordinals.isEmpty()) {
          listener.putNext();
        }
        listener.completed();
      }
    }

    /** Emit the pre-2026-09-12 acknowledgement, to pin the compatibility path. */
    boolean legacyAcknowledgementWidth;

    private long commitVersion;

    @Override
    public Runnable acceptPut(
        FlightProducer.CallContext context,
        FlightStream stream,
        FlightProducer.StreamListener<PutResult> acknowledgements) {
      return () -> {
        long rows = 0;
        boolean remove =
            Arrays.equals(
                stream.getDescriptor().getCommand(), "remove".getBytes(StandardCharsets.US_ASCII));
        while (stream.next()) {
          VectorSchemaRoot root = stream.getRoot();
          if (root.getVector("payload") != null) {
            rows += acceptContainers(root);
            continue;
          }
          UInt8Vector keys = (UInt8Vector) root.getVector("key");
          UInt8Vector ordinals = (UInt8Vector) root.getVector("ordinal");
          for (int row = 0; row < root.getRowCount(); row++) {
            NavigableSet<Long> set = values.computeIfAbsent(keys.get(row), ignored -> newSet());
            if (remove) {
              set.remove(ordinals.get(row));
            } else {
              set.add(ordinals.get(row));
            }
            rows++;
          }
        }
        // Sixteen bytes -- rows, then the commit version -- because that is what a
        // current server sends. This fixture emitted only the row count until
        // 2026-09-12, which made it encode the obsolete contract it exists to
        // validate: the client's 8-byte-only decoder passed against it while every
        // real ingest failed. `legacyAcknowledgementWidth` covers the short form.
        long width = legacyAcknowledgementWidth ? Long.BYTES : 2L * Long.BYTES;
        try (ArrowBuf metadata = allocator.buffer(width)) {
          for (int index = 0; index < Long.BYTES; index++) {
            metadata.setByte(index, (int) (rows >>> (index * Byte.SIZE)) & 0xff);
          }
          if (!legacyAcknowledgementWidth) {
            commitVersion++;
            for (int index = 0; index < Long.BYTES; index++) {
              metadata.setByte(
                  Long.BYTES + index, (int) (commitVersion >>> (index * Byte.SIZE)) & 0xff);
            }
          }
          metadata.writerIndex(width);
          metadata.getReferenceManager().retain();
          try (PutResult result = PutResult.metadata(metadata)) {
            acknowledgements.onNext(result);
          }
        }
        acknowledgements.onCompleted();
      };
    }

    /**
     * Applies a container batch, and acknowledges what the payloads held.
     *
     * <p>Decoded rather than trusted: the acknowledgement counts the values {@link PayloadDecoder}
     * read out of each payload, not the cardinality column, so a client whose column disagrees with
     * its payload sees the same mismatch a real server would refuse it for.
     */
    private long acceptContainers(VectorSchemaRoot root) {
      containerBatches++;
      UInt8Vector keys = (UInt8Vector) root.getVector("key");
      UInt8Vector prefixes = (UInt8Vector) root.getVector("prefix48");
      UInt1Vector kinds = (UInt1Vector) root.getVector("kind");
      UInt4Vector cardinalities = (UInt4Vector) root.getVector("cardinality");
      VarBinaryVector payloads = (VarBinaryVector) root.getVector("payload");
      assertEquals(
          List.of(
              new Field("key", FieldType.notNullable(new ArrowType.Int(64, false)), null),
              new Field("prefix48", FieldType.notNullable(new ArrowType.Int(64, false)), null),
              new Field("kind", FieldType.notNullable(new ArrowType.Int(8, false)), null),
              new Field("cardinality", FieldType.notNullable(new ArrowType.Int(32, false)), null),
              new Field("payload", FieldType.notNullable(new ArrowType.Binary()), null)),
          root.getSchema().getFields(),
          "the server picks the container wire by comparing schemas exactly");
      long rows = 0;
      for (int row = 0; row < root.getRowCount(); row++) {
        NavigableSet<Long> set = values.computeIfAbsent(keys.get(row), ignored -> newSet());
        long prefix = prefixes.get(row);
        List<Integer> decoded = PayloadDecoder.decode(kinds.get(row), payloads.get(row));
        if (decoded.size() != Integer.toUnsignedLong(cardinalities.get(row))) {
          containerCardinalityMismatches++;
        }
        for (int value : decoded) {
          set.add(prefix << 16 | value);
        }
        rows += decoded.size();
      }
      return rows;
    }

    int containerBatches;
    int containerCardinalityMismatches;

    @Override
    public void doAction(
        FlightProducer.CallContext context,
        Action action,
        FlightProducer.StreamListener<Result> listener) {
      byte[] body =
          switch (action.getType()) {
            case "stats" ->
                // Fields 1-5, then field 6 -- the capability bitmask.
                new byte[] {
                  0x08, (byte) 0x80, 0x08, 0x10, 0x40, 0x18, (byte) 0x80, 0x01,
                  0x20, 0x02, 0x28, 0x04, 0x30, 0x03
                };
            default -> throw new IllegalArgumentException("unknown action");
          };
      listener.onNext(new Result(body));
      listener.onCompleted();
    }

    private FlightInfo infoForKey(long key) {
      return info(FlightDescriptor.command(littleEndianBytes(key)), key, values.get(key).size());
    }

    private FlightInfo info(FlightDescriptor descriptor, long key, long records) {
      return new FlightInfo(
          ORDINAL_SCHEMA,
          descriptor,
          List.of(new FlightEndpoint(new Ticket(ticket(VERSION, key)))),
          -1,
          records);
    }

    // Every word is written explicitly, including the representation. Leaving
    // the tail of the buffer to its zeroes would make this fake agree with
    // `QueryTicket.HEADER_LENGTH` whatever that constant said, which is how a
    // 40-byte header survived here for a week after the server moved to 48.
    private static byte[] ticket(long version, long key) {
      return ByteBuffer.allocate(QueryTicket.HEADER_LENGTH)
          .order(ByteOrder.LITTLE_ENDIAN)
          .putLong(version)
          .putLong(key)
          .putLong(0)
          .putLong(1L << 48)
          .putLong(0)
          .putLong(SetWire.ORDINALS.code())
          .array();
    }
  }

  private static byte[] littleEndianBytes(long value) {
    return ByteBuffer.allocate(Long.BYTES).order(ByteOrder.LITTLE_ENDIAN).putLong(value).array();
  }

  private static long littleEndianLong(byte[] value) {
    return ByteBuffer.wrap(value).order(ByteOrder.LITTLE_ENDIAN).getLong();
  }

  @Test
  // FlightServer.close exposes InterruptedException; the test deliberately owns it here.
  @SuppressWarnings("try")
  void containerChunksReachTheServerAsOneStreamAndAreCountedInOrdinals() throws Exception {
    try (RootAllocator allocator = new RootAllocator()) {
      TestProducer producer = new TestProducer(allocator);
      Location listen = Location.forGrpcInsecure("127.0.0.1", 0);
      try (FlightServer server = FlightServer.builder(allocator, listen, producer).build().start();
          YesnoClient client = YesnoClient.connect(allocator, server.getLocation())) {
        // 2049 chunks, so the stream needs a second batch, and all three kinds.
        List<Long> ordinals = new ArrayList<>();
        for (long chunk = 0; chunk < 2049; chunk++) {
          ordinals.add(chunk << 16 | 7);
        }
        for (long value = 0; value < 30000; value += 2) {
          ordinals.add(5000L << 16 | value); // a bitmap
        }
        for (long value = 100; value < 400; value++) {
          ordinals.add(6000L << 16 | value); // a run, of two intervals
          ordinals.add(6000L << 16 | (value + 1000));
        }
        long[] raw = ordinals.stream().mapToLong(Long::longValue).toArray();
        List<ContainerChunk> chunks = ContainerChunk.ofOrdinals(21, raw);
        assertEquals(2051, chunks.size());
        assertEquals(
            List.of(ContainerChunk.KIND_ARRAY, ContainerChunk.KIND_BITMAP, ContainerChunk.KIND_RUN),
            chunks.stream().map(ContainerChunk::kind).distinct().sorted().toList());

        YesnoClient.IngestAck ack = client.applyContainers(chunks);
        assertEquals(raw.length, ack.rows(), "acknowledged in ordinals, not chunks");
        assertTrue(ack.version() > 0);
        assertEquals(2, producer.containerBatches);
        assertEquals(0, producer.containerCardinalityMismatches);
        NavigableSet<Long> want = newSet();
        for (long ordinal : raw) {
          want.add(ordinal);
        }
        assertEquals(want, producer.values.get(21L));

        RoaringBitmap bitmap = RoaringBitmap.bitmapOf(1, 2, 3, -1);
        assertEquals(4, client.insertContainers(22, bitmap).rows());
        assertEquals(bitmap, client.getRoaringBitmap(22));

        // A chunk whose cardinality column claims more than its payload holds:
        // the comparison against the acknowledgement is what notices.
        ContainerChunk lying =
            new ContainerChunk(23, 0, ContainerChunk.KIND_ARRAY, 3, new byte[] {1, 0, 2, 0});
        IllegalStateException refused =
            assertThrows(IllegalStateException.class, () -> client.applyContainers(List.of(lying)));
        assertTrue(refused.getMessage().contains("acknowledged 2 of 3 container ordinals"), refused.getMessage());

        assertEquals(0, client.applyContainers(List.of()).rows());
      }
    }
  }

  @org.junit.jupiter.api.Test
  void aMutationIsValidatedOnEveryConstructionPath() {
    // The factories are not the only way in; this is a record.
    assertThrows(
        IllegalArgumentException.class, () -> new Mutation(1, 2, 3, Mutation.OP_INSERT));
    assertThrows(
        IllegalArgumentException.class, () -> new Mutation(1, 5, 0, Mutation.OP_DELETE_KEY));
    assertThrows(
        IllegalArgumentException.class, () -> new Mutation(1, 9, 4, Mutation.OP_INSERT_RANGE));
    assertThrows(IllegalArgumentException.class, () -> new Mutation(1, 0, 0, (byte) 99));
    assertThrows(
        IllegalArgumentException.class, () -> new Mutation(1, -1L, -1L, Mutation.OP_INSERT));

    assertEquals(new Mutation(1, 2, 2, Mutation.OP_INSERT), Mutation.insert(1, 2));
    assertEquals(new Mutation(7, 0, 0, Mutation.OP_DELETE_KEY), Mutation.deleteKey(7));
    assertEquals(new Mutation(1, 5, 9, Mutation.OP_INSERT_RANGE), Mutation.insertRange(1, 5, 9));
  }

  @Test
  void conditionalRowsHavePointBoundsOrAnUnsignedTakeCount() {
    assertEquals(new Mutation(1, 2, 2, (byte) 5), Mutation.insertIfAbsent(1, 2));
    assertEquals(new Mutation(1, 2, 2, (byte) 6), Mutation.removeIfPresent(1, 2));
    assertEquals(new Mutation(1, 2, 9, (byte) 7, 2, 0L),
        Mutation.takeFirstAbsentInto(1, 2, 9, 2, 0));
    assertEquals(new Mutation(1, 2, -2L, (byte) 7, 0xffff_ffffL, null),
        Mutation.takeFirstAbsent(1, 2, -2L, 0xffff_ffffL));
    for (byte op : new byte[] {Mutation.OP_INSERT_IF_ABSENT, Mutation.OP_REMOVE_IF_PRESENT}) {
      assertThrows(IllegalArgumentException.class, () -> new Mutation(1, 2, 3, op));
      assertThrows(IllegalArgumentException.class, () -> new Mutation(1, 2, 2, op, 0, 7L));
    }
    assertThrows(IllegalArgumentException.class, () -> Mutation.takeFirstAbsent(1, 0, 3, 0));
    assertThrows(IllegalArgumentException.class, () -> Mutation.takeFirstAbsent(1, 0, 3, 1L << 32));
    assertThrows(IllegalArgumentException.class, () -> Mutation.takeFirstAbsent(1, 3, 2, 1));
    assertThrows(IllegalArgumentException.class, () -> Mutation.takeFirstAbsent(1, 0, -1L, 1));
  }

  @Test
  void takeResultsMustMatchEachRequestExactlyOnce() {
    byte[] tail = ByteBuffer.allocate(24).order(ByteOrder.LITTLE_ENDIAN)
        .putInt(2).putInt(2).putLong(3).putLong(-2L).array();
    Map<Long, Long> requests = Map.of(2L, 2L);
    assertEquals(Map.of(2L, List.of(3L, -2L)), YesnoClient.decodeTaken(tail, requests));
    for (int end = 0; end < tail.length; end++) {
      byte[] shortTail = Arrays.copyOf(tail, end);
      assertThrows(IllegalStateException.class, () -> YesnoClient.decodeTaken(shortTail, requests));
    }
    byte[] duplicate = ByteBuffer.allocate(48).put(tail).put(tail).array();
    assertThrows(IllegalStateException.class, () -> YesnoClient.decodeTaken(duplicate, requests));
    assertThrows(IllegalStateException.class, () -> YesnoClient.decodeTaken(tail, Map.of(1L, 2L)));
    assertThrows(IllegalStateException.class, () -> YesnoClient.decodeTaken(tail, Map.of(2L, 3L)));
  }

  @Test
  void failedRowsComeFromTheBinaryTrailerOnly() {
    CallStatus status = CallStatus.INVALID_ARGUMENT.withDescription("failed rows 1 and 4");
    assertTrue(YesnoClient.failedRows(status.toRuntimeException()).isEmpty());
    ErrorFlightMetadata metadata = new ErrorFlightMetadata();
    metadata.insert("yesno-failed-rows-bin", new byte[] {1, 0});
    assertTrue(YesnoClient.failedRows(status.withMetadata(metadata).toRuntimeException()).isEmpty());
    metadata.insert("yesno-failed-rows-bin", new byte[] {0, 0, 0, 0, 0, 1, 0, 0});
    assertEquals(List.of(0L, 256L),
        YesnoClient.failedRows(status.withMetadata(metadata).toRuntimeException()));
  }
}
