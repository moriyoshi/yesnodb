//! One residue class of the ordinal space, `{ o : o mod n == r }`, counted and
//! extracted a container at a time.
//!
//! # Why an interleaved constituent is worth its own kernel
//!
//! Constituent `r` of [`ViewLayout::Interleaved`](super::ViewLayout) over `n`
//! sets **is** this residue class, and its logical ordinal is `( o - r ) / n`.
//! The generic walk ( `OrdSet::for_each_logical`, and the ordinal loop at the
//! bottom of `add_view_cardinalities` ) sends every *stored* ordinal through
//! [`View::logical_of`](super::View::logical_of), a 64-bit `%` and `/` each. So
//! it costs the whole packed set, not the constituent being asked about: one
//! constituent of 64 costs as much as all 64 together.
//!
//! The class has structure that each container kind can use without walking:
//!
//! - **Bitmap.** Within a chunk the class is periodic with period `lcm( n, 64 )`
//!   bits, which is `period = n / gcd( n, 64 )` words. For `n <= 64` the class
//!   is a repeating mask of at most 64 words, and the count is a masked
//!   popcount over the 1 024 words, independent of density. Above 64 the class
//!   puts at most one bit in a word, and probing its `65 536 / n` positions is
//!   cheaper than the masked pass.
//! - **Array.** A residue test with no 64-bit division: Lemire's `fastmod` ( two
//!   multiplies ) for the chunk-local value, and a mask when `n` is a power of
//!   two.
//! - **Run.** Closed form. An interval holds `count_le( b ) - count_le( a - 1 )`
//!   members, and they are **consecutive** logical ordinals, so extraction
//!   emits a range of `x` with no test at all.
//!
//! A chunk's own phase, `chunk_base( prefix ) mod n`, decides which
//! chunk-local residue the class needs there, so the mask is rebuilt only when
//! that residue changes, which is never when `n` divides 65 536.
//!
//! Logical ordinals come from an exact division, `( o - r ) / n`, done as a
//! shift by `n`'s power of two and a multiply by its odd part's inverse mod
//! `2^64`. It is exact because `o - r` is a multiple of `n` by construction.
//!
//! # The generic walk stays the oracle
//!
//! Same contract as [`ops::generic`](crate::ops::generic): every arm here is
//! diffed against the walk in this module's caller and against an independent
//! `BTreeSet` recomputation in `tests/proptest_oracle.rs`, and the walk is not
//! deleted because these arms are faster. It still answers `Blocked` views.
//!
//! # Measured ( 2026-12-19, AArch64 )
//!
//! The first measurement used a standalone prototype against the shipped walk,
//! over 64 chunks at six shapes and moduli 2 to 1 000, three runs each. It
//! agreed with `view_cardinality` and `view_select` on every residue first.
//! One constituent's count was 6-53x faster on arrays, 85-1 900x on bitmaps,
//! and 44x to 2 400x on runs. Extraction was 1.1-1.8x on arrays, where the
//! output allocation dominates, and up to 1 100x on long runs, where the output
//! is a range. Every constituent's count at once
//! is a different trade, because `n` masked passes against one walk loses when
//! `n` is large and the bitmap sparse; [`bitmap_batch_pays`] is that
//! comparison. The figures are in `.agents/docs/JOURNAL.md` under the same
//! date.

use crate::{chunk_base, unstable_arrow, Container, Prefix48};

/// The longest repeating mask, in words. `n / gcd( n, 64 )` is at most 64 for
/// `n <= 64`, and above that the bitmap arm probes instead.
const MAX_PERIOD: usize = 64;

/// Roughly how many masked words cost as much as one step of the generic
/// ordinal walk.
///
/// **A measured cost ratio, not a tuning knob.** On the 2026-12-19 run a walk
/// step cost 2.1-2.9 ns ( 64 bitmaps at 25 % and 50 % density ). A masked word
/// cost 0.14 ns at `n = 64` and 0.55 ns at `n = 3`, where the short period
/// keeps the loop from vectorizing as well. The low end of that 4-16 range
/// errs toward the walk. A sparse bitmap at large `n`, which those per-word
/// costs predict would lose, is declined. Measured bitmaps at 25 % and 50 %
/// density are admitted at every `n <= 64`, and won 3.2-56x there.
const WALK_STEP_IN_WORDS: u64 = 4;

/// Should `n` masked passes over a bitmap of `len` values replace one walk?
#[inline]
pub(super) fn bitmap_batch_pays(n: u32, len: u32) -> bool {
    n as usize <= MAX_PERIOD && u64::from(n) * 1_024 <= u64::from(len) * WALK_STEP_IN_WORDS
}

pub(super) struct Residue {
    n: u64,
    r: u64,
    /// Lemire's `fastmod` constant, `floor( ( 2^64 - 1 ) / n ) + 1`, which
    /// wraps to zero at `n = 1`, where every remainder is zero anyway.
    fastmod: u64,
    /// `n = odd << shift`, and `inv * odd == 1 mod 2^64`.
    shift: u32,
    inv: u64,
    /// Words in one period of the bitmap mask, when `n <= 64`.
    period: usize,
    /// The chunk-local residue `mask` was built for.
    mask_for: Option<u64>,
    mask: [u64; MAX_PERIOD],
}

impl Residue {
    /// The class of constituent `r` of an interleaved view over `n` sets.
    pub(super) fn new(n: u32, r: u32) -> Self {
        debug_assert!(n > 0 && r < n, "residue {r} of {n}");
        let n = u64::from(n);
        let shift = n.trailing_zeros();
        let odd = n >> shift;
        // Newton's iteration doubles the correct low bits each step, and `odd`
        // is its own inverse mod 8, so five steps reach 96 > 64 bits.
        let mut inv = odd;
        for _ in 0..5 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(odd.wrapping_mul(inv)));
        }
        debug_assert_eq!(odd.wrapping_mul(inv), 1);
        Residue {
            n,
            r: u64::from(r),
            fastmod: (u64::MAX / n).wrapping_add(1),
            shift,
            inv,
            period: (n / gcd(n, 64)) as usize,
            mask_for: None,
            mask: [0; MAX_PERIOD],
        }
    }

    /// `v mod n` for a chunk-local value. Exact for every `v < 2^32` and every
    /// `n < 2^32`, which a `u32` arity guarantees.
    #[inline]
    fn rem(&self, v: u16) -> u64 {
        let low = self.fastmod.wrapping_mul(u64::from(v));
        ((u128::from(low) * u128::from(self.n)) >> 64) as u64
    }

    /// The residue a chunk-local value must have for its ordinal to be in the
    /// class.
    #[inline]
    fn local(&self, prefix: Prefix48) -> u64 {
        let phase = chunk_base(prefix) % self.n;
        (self.r + self.n - phase) % self.n
    }

    /// `( o - r ) / n` for a member `o`.
    #[inline]
    fn logical(&self, o: u64) -> u64 {
        ((o - self.r) >> self.shift).wrapping_mul(self.inv)
    }

    /// Members of the class among chunk-local values `0..=t`.
    #[inline]
    fn count_le(&self, t: u64, local: u64) -> u64 {
        if t < local {
            0
        } else {
            (t - local) / self.n + 1
        }
    }

    /// Members in the inclusive chunk-local interval `[ a, b ]`.
    #[inline]
    fn count_in(&self, a: u16, b: u16, local: u64) -> u64 {
        let below = match a {
            0 => 0,
            a => self.count_le(u64::from(a) - 1, local),
        };
        self.count_le(u64::from(b), local) - below
    }

    /// The repeating bitmap mask for one chunk-local residue. `n <= 64` only.
    fn mask(&mut self, local: u64) -> &[u64] {
        debug_assert!(self.n as usize <= MAX_PERIOD);
        if self.mask_for != Some(local) {
            let bits = self.period * 64;
            self.mask[..self.period].fill(0);
            let mut j = local as usize;
            while j < bits {
                self.mask[j >> 6] |= 1 << (j & 63);
                j += self.n as usize;
            }
            self.mask_for = Some(local);
        }
        &self.mask[..self.period]
    }

    /// Chunk-local values of the class, for a test-per-value container.
    #[inline]
    fn matches(&self, v: u16, local: u64) -> bool {
        if self.n.is_power_of_two() {
            u64::from(v) & (self.n - 1) == local
        } else {
            self.rem(v) == local
        }
    }

    /// How many of this chunk's ordinals are in the class.
    pub(super) fn count(&mut self, prefix: Prefix48, c: &Container) -> u64 {
        let local = self.local(prefix);
        match c {
            Container::Run(run) => (0..run.nruns())
                .map(|i| self.count_in(run.start(i), run.end(i), local))
                .sum(),
            Container::Bitmap(_) => match unstable_arrow::bitmap_words(c) {
                Some(words) if self.n as usize <= MAX_PERIOD => {
                    let mask = self.mask(local);
                    masked_popcount(words, mask)
                }
                Some(words) => {
                    let mut hits = 0u64;
                    let mut j = local;
                    while j < 65_536 {
                        hits += (words[(j >> 6) as usize] >> (j & 63)) & 1;
                        j += self.n;
                    }
                    hits
                }
                // `bitmap_words` declines a healthy store-backed payload that
                // is not u64-aligned. It is not a kind check.
                None => c.iter().filter(|&v| self.matches(v, local)).count() as u64,
            },
            Container::Array(a) => a
                .as_slice()
                .iter()
                .filter(|&&v| self.matches(v, local))
                .count() as u64,
        }
    }

    /// Append this chunk's members as logical ordinals, ascending.
    ///
    /// Ascending across calls too, given prefix-ordered chunks: the logical
    /// ordinal is monotone in the physical one.
    pub(super) fn select_into(&mut self, prefix: Prefix48, c: &Container, out: &mut Vec<u64>) {
        let base = chunk_base(prefix);
        let local = self.local(prefix);
        match c {
            Container::Run(run) => {
                for i in 0..run.nruns() {
                    let (a, b) = (run.start(i), run.end(i));
                    let members = self.count_in(a, b, local);
                    if members == 0 {
                        continue;
                    }
                    // The first member at or after `a`; the rest follow at
                    // stride `n`, so their logical ordinals are consecutive.
                    let a = u64::from(a);
                    let first = a + (local + self.n - a % self.n) % self.n;
                    let x = self.logical(base + first);
                    out.extend(x..x + members);
                }
            }
            Container::Bitmap(_) => match unstable_arrow::bitmap_words(c) {
                Some(words) if self.n as usize <= MAX_PERIOD => {
                    let period = self.period;
                    // `logical` by value, since the mask borrows `self`.
                    let (r, shift, inv) = (self.r, self.shift, self.inv);
                    let mask = self.mask(local);
                    for (w, &word) in words.iter().enumerate() {
                        let mut hit = word & mask[w % period];
                        while hit != 0 {
                            let j = (w as u64) << 6 | u64::from(hit.trailing_zeros());
                            out.push(((base + j - r) >> shift).wrapping_mul(inv));
                            hit &= hit - 1;
                        }
                    }
                }
                Some(words) => {
                    let mut j = local;
                    while j < 65_536 {
                        if (words[(j >> 6) as usize] >> (j & 63)) & 1 == 1 {
                            out.push(self.logical(base + j));
                        }
                        j += self.n;
                    }
                }
                None => self.select_values(c.iter(), base, local, out),
            },
            Container::Array(a) => {
                self.select_values(a.as_slice().iter().copied(), base, local, out)
            }
        }
    }

    fn select_values(
        &self,
        values: impl Iterator<Item = u16>,
        base: u64,
        local: u64,
        out: &mut Vec<u64>,
    ) {
        for v in values {
            if self.matches(v, local) {
                out.push(self.logical(base + u64::from(v)));
            }
        }
    }
}

/// Every residue's count for one run container, in `O( runs + min( n, len ) )`.
///
/// An interval of length `len` gives `len / n` members to **every** residue and
/// one more to the `len mod n` residues that start where it does. The first
/// part is one shared addend rather than `n` writes, and is spread over `counts`
/// once per container, which is never more work than walking the `len >= n`
/// members that produced it. The second part touches fewer than `min( n, len )`
/// residues. So this is never more work than the ordinal walk, whatever `n` is.
pub(super) fn add_run_residues(
    n: u32,
    prefix: Prefix48,
    run: &crate::container::RunContainer,
    counts: &mut [u64],
) {
    let n64 = u64::from(n);
    let phase = chunk_base(prefix) % n64;
    let mut everyone = 0u64;
    for i in 0..run.nruns() {
        let a = u64::from(run.start(i));
        let len = u64::from(run.end(i)) - a + 1;
        everyone += len / n64;
        let mut owner = (phase + a) % n64;
        for _ in 0..len % n64 {
            counts[owner as usize] += 1;
            owner += 1;
            if owner == n64 {
                owner = 0;
            }
        }
    }
    if everyone > 0 {
        for count in counts.iter_mut() {
            *count += everyone;
        }
    }
}

/// `sum( popcount( words[ w ] & mask[ w mod period ] ) )`.
#[inline]
fn masked_popcount(words: &[u64], mask: &[u64]) -> u64 {
    if let [m] = mask {
        return words.iter().map(|w| u64::from((w & m).count_ones())).sum();
    }
    words
        .chunks(mask.len())
        .map(|block| {
            block
                .iter()
                .zip(mask)
                .map(|(w, m)| u64::from((w & m).count_ones()))
                .sum::<u64>()
        })
        .sum()
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}
