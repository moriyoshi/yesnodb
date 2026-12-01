package dev.yesnodb.client;

/**
 * Server space and reader counters; every component carries raw unsigned 64-bit bits.
 *
 * <p>{@code features} is the server's capability bitmask. A server predating the field reports
 * zero, because protobuf decodes an absent field as its default.
 */
public record ServerStats(
    long allocatedBytes,
    long deferredBytes,
    long walBytes,
    long liveReaders,
    long shards,
    long features) {

  /** Mixed-operation {@code apply} DoPut streams. */
  public static final long FEATURE_MIXED_PUT = 1L << 0;

  /** Write transactions spanning several calls. */
  public static final long FEATURE_WRITE_TRANSACTIONS = 1L << 1;

  /**
   * Container payloads on the write wire, which cost 64.8x less than one row per set bit.
   *
   * <p>Ask before {@link YesnoClient#applyContainers}: a server without it refuses the batch.
   */
  public static final long FEATURE_CONTAINER_PUT = 1L << 2;

  /**
   * Conditional operations in an apply: insert-if-absent, remove-if-present and take-first-absent,
   * all or nothing across the batch.
   *
   * <p>Declared so this client can name every bit the server advertises. Only the Go client can
   * send these operations so far.
   */
  public static final long FEATURE_CONDITIONAL_APPLY = 1L << 3;

  /** Whether every bit in {@code wanted} is implemented. */
  public boolean supports(long wanted) {
    return (features & wanted) == wanted;
  }
}
