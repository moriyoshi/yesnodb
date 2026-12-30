package dev.yesnodb.client;

/**
 * One mixed-operation DoPut row. Only a take uses {@code count} and an optional mirror key.
 *
 * <p>Build these with the factory methods rather than the constructor: a single-ordinal operation
 * is a range whose bounds are equal, and the wire cannot detect a caller getting that wrong.
 *
 * <p>Keys and ordinals carry raw unsigned 64-bit bits, as elsewhere in this client.
 */
public record Mutation(long key, long lo, long hi, byte op, long count, Long also) {

  /** Construct a mutation without a take count or mirror key. */
  public Mutation(long key, long lo, long hi, byte op) {
    this(key, lo, hi, op, 0, null);
  }

  /** Row operations. These numbers go on the wire and are never reordered. */
  public static final byte OP_INSERT = 0;

  public static final byte OP_REMOVE = 1;
  public static final byte OP_INSERT_RANGE = 2;
  public static final byte OP_REMOVE_RANGE = 3;
  public static final byte OP_DELETE_KEY = 4;

  public static final byte OP_INSERT_IF_ABSENT = 5;
  public static final byte OP_REMOVE_IF_PRESENT = 6;
  public static final byte OP_TAKE_FIRST_ABSENT = 7;

  /** Insert only if the ordinal is absent before the batch. */
  public static Mutation insertIfAbsent(long key, long ordinal) {
    return new Mutation(key, ordinal, ordinal, OP_INSERT_IF_ABSENT);
  }

  /** Remove only if the ordinal is present before the batch. */
  public static Mutation removeIfPresent(long key, long ordinal) {
    return new Mutation(key, ordinal, ordinal, OP_REMOVE_IF_PRESENT);
  }

  /**
   * Insert the lowest {@code count} free ordinals in the inclusive range.
   * Earlier inserts in this batch reserve their ordinals too. If too few are free the whole
   * batch fails. Use {@link YesnoClient#applyConditional} to receive the choices.
   */
  public static Mutation takeFirstAbsent(long key, long lo, long hi, long count) {
    return new Mutation(key, lo, hi, OP_TAKE_FIRST_ABSENT, count, null);
  }

  /** Like {@link #takeFirstAbsent}, also inserting the choices under {@code also}. */
  public static Mutation takeFirstAbsentInto(long key, long lo, long hi, long count, long also) {
    return new Mutation(key, lo, hi, OP_TAKE_FIRST_ABSENT, count, also);
  }

  /** Add one ordinal to a key. */
  public static Mutation insert(long key, long ordinal) {
    return new Mutation(key, ordinal, ordinal, OP_INSERT);
  }

  /** Drop one ordinal from a key. */
  public static Mutation remove(long key, long ordinal) {
    return new Mutation(key, ordinal, ordinal, OP_REMOVE);
  }

  /** Add the inclusive range {@code [lo, hi]} to a key. */
  public static Mutation insertRange(long key, long lo, long hi) {
    return new Mutation(key, lo, hi, OP_INSERT_RANGE);
  }

  /** Drop the inclusive range {@code [lo, hi]} from a key. */
  public static Mutation removeRange(long key, long lo, long hi) {
    return new Mutation(key, lo, hi, OP_REMOVE_RANGE);
  }

  /** Drop every ordinal under a key. */
  public static Mutation deleteKey(long key) {
    return new Mutation(key, 0, 0, OP_DELETE_KEY);
  }

  /**
   * Rejects everything the server rejects, so a malformed mutation fails here rather than after a
   * round trip and a partially staged transaction.
   */
  public Mutation {
    if (op == OP_TAKE_FIRST_ABSENT) {
      if (count < 1 || count > 0xffff_ffffL) {
        throw new IllegalArgumentException("a take count must be between 1 and 4294967295");
      }
    } else if (count != 0 || also != null) {
      throw new IllegalArgumentException("only a take can have a count or mirror key");
    }
    switch (op) {
      case OP_DELETE_KEY -> {
        // Carries no ordinals, so the ceiling and the ordering do not apply --
        // but the server refuses a whole-key delete that carries bounds rather
        // than ignoring them, so this does too.
        if (lo != 0 || hi != 0) {
          throw new IllegalArgumentException(
              "delete of key "
                  + UnsignedLongs.toString(key)
                  + " carries bounds "
                  + UnsignedLongs.toString(lo)
                  + "..="
                  + UnsignedLongs.toString(hi)
                  + "; it names no range");
        }
      }
      case OP_INSERT, OP_REMOVE, OP_INSERT_RANGE, OP_REMOVE_RANGE,
          OP_INSERT_IF_ABSENT, OP_REMOVE_IF_PRESENT, OP_TAKE_FIRST_ABSENT -> {
        if (lo == -1L || hi == -1L) {
          throw new IllegalArgumentException(
              "the maximum unsigned 64-bit value is reserved and cannot be stored as an ordinal");
        }
        if (Long.compareUnsigned(lo, hi) > 0) {
          throw new IllegalArgumentException(
              "range lower bound "
                  + UnsignedLongs.toString(lo)
                  + " is above upper bound "
                  + UnsignedLongs.toString(hi));
        }
        // A point operation is a range whose bounds are equal. Sending one
        // with hi != lo is a transposed argument, not a range.
        if ((op == OP_INSERT || op == OP_REMOVE
                || op == OP_INSERT_IF_ABSENT || op == OP_REMOVE_IF_PRESENT)
            && lo != hi) {
          throw new IllegalArgumentException(
              "point operation on key "
                  + UnsignedLongs.toString(key)
                  + " has lo "
                  + UnsignedLongs.toString(lo)
                  + " and hi "
                  + UnsignedLongs.toString(hi)
                  + "; set hi == lo, or use the range operation");
        }
      }
      default -> throw new IllegalArgumentException("unknown mutation op " + op);
    }
  }
}
