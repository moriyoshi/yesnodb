//! The chunk directory of one generation, split into immutable pages under a
//! small root object. A publication rewrites the root and only the pages whose
//! entries changed. A reader fetches only the pages it does not hold yet.
//!
//! The new pages of one publication share an object, so scattered changes cost
//! bytes but not requests. An object stays alive while any of its pages is in
//! use. Entries and page references are fixed-size little-endian records.
//!
//! Pages are ordered by (key, prefix) and cover disjoint ranges, so one large
//! key can span several of them. HEAD names the root and carries the sum of all
//! entry checksums. That sum is maintained page by page, and a mismatch means
//! that the pages do not add up to the generation HEAD describes.
use super::*;
use futures::{StreamExt, TryStreamExt};
use std::collections::{BTreeMap, HashMap};

/// Split above this many entries. Each changed entry can rewrite one page, and
/// each page adds one reference to the root, so neither may dominate.
const MAX: usize = 128;
/// Leave room for insertions when splitting.
const FILL: usize = 96;
/// Merge a rewritten page below this size into a neighbour that has room.
const MIN: usize = 32;
/// Bound concurrent transfers of metadata objects.
pub(super) const TRANSFERS: usize = 8;

/// A new object with its name.
pub(super) type Upload = (Uuid, Vec<u8>);
/// Position of a chunk in the whole database.
pub(super) type At = (u64, u64);

/// Fixed-size binary stored as lowercase hexadecimal text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Hex<const N: usize>(pub(super) [u8; N]);
impl<const N: usize> Serialize for Hex<N> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use std::fmt::Write;
        let mut text = String::with_capacity(2 * N);
        for byte in self.0 {
            let _ = write!(text, "{byte:02x}");
        }
        s.serialize_str(&text)
    }
}
impl<'de, const N: usize> Deserialize<'de> for Hex<N> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let text = std::borrow::Cow::<'de, str>::deserialize(d)?;
        let bad = || serde::de::Error::custom("invalid hexadecimal field");
        if text.len() != 2 * N || !text.is_ascii() {
            return Err(bad());
        }
        let mut out = [0; N];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
        }
        Ok(Self(out))
    }
}
pub(super) fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Read fixed-size fields in order.
struct Fields<'a>(&'a [u8]);
impl Fields<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk().ok_or(Error::Invalid)?;
        self.0 = rest;
        Ok(*head)
    }
    fn u32(&mut self) -> Result<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Result<u64> {
        self.take().map(u64::from_le_bytes)
    }
}

/// One container and the place of its payload.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Chunk {
    pub(super) key: u64,
    pub(super) prefix: u64,
    pub(super) kind: u8,
    pub(super) card: u32,
    /// Checksum of the position and the values, whatever their encoding.
    pub(super) logical: [u8; 16],
    /// Checksum of the encoded payload.
    pub(super) digest: [u8; 32],
    pub(super) segment: Uuid,
    pub(super) offset: u32,
    pub(super) len: u32,
}
impl Chunk {
    pub(super) fn at(&self) -> At {
        (self.key, self.prefix)
    }
    fn valid(&self) -> bool {
        self.prefix < 1 << 48
            && (1..=65536).contains(&self.card)
            && self.kind <= 2
            && self.len != 0
            && self
                .offset
                .checked_add(self.len)
                .is_some_and(|end| end as usize <= TARGET)
    }
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend(self.key.to_le_bytes());
        out.extend(self.prefix.to_le_bytes());
        out.extend(self.logical);
        out.extend(self.digest);
        out.extend(self.segment.as_bytes());
        out.extend(self.offset.to_le_bytes());
        out.extend(self.len.to_le_bytes());
        out.extend(self.card.to_le_bytes());
        out.extend([self.kind, 0, 0, 0]);
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        let mut f = Fields(bytes);
        let chunk = Self {
            key: f.u64()?,
            prefix: f.u64()?,
            logical: f.take()?,
            digest: f.take()?,
            segment: Uuid::from_bytes(f.take()?),
            offset: f.u32()?,
            len: f.u32()?,
            card: f.u32()?,
            kind: match f.take()? {
                [kind, 0, 0, 0] => kind,
                _ => return Err(Error::Invalid),
            },
        };
        if !chunk.valid() {
            return Err(Error::Invalid);
        }
        Ok(chunk)
    }
}
const ENTRY: usize = 96;

#[derive(Clone, PartialEq, Eq)]
struct PageRef {
    object: Uuid,
    digest: [u8; 32],
    key: u64,
    prefix: u64,
    offset: u32,
    count: u32,
}
impl PageRef {
    fn range(&self) -> std::ops::Range<u64> {
        let start = u64::from(self.offset);
        start..start + u64::from(self.count) * ENTRY as u64
    }
}
const MAGIC: [u8; 8] = *b"yesnoCD2";

#[derive(Clone)]
struct Page {
    at: PageRef,
    chunks: Arc<Vec<Chunk>>,
    sum: u128,
}
impl Page {
    fn first(&self) -> At {
        (self.at.key, self.at.prefix)
    }
}
// Every term covers its own position, so moving or swapping entries changes
// the sum. It guards against defects, not against a hostile writer.
fn sum(chunks: &[Chunk]) -> u128 {
    chunks
        .iter()
        .fold(0, |n, c| n.wrapping_add(u128::from_be_bytes(c.logical)))
}

/// All pages of one generation. Cloning and reuse share the entries.
#[derive(Clone, Default)]
pub(super) struct Manifest {
    pages: Vec<Page>,
}

/// Replacement entries for closed, sorted, disjoint ranges of positions.
#[derive(Default)]
pub(super) struct Edits {
    pub(super) ranges: Vec<(At, At)>,
    pub(super) chunks: Vec<Chunk>,
}

enum Draft {
    Kept(Page),
    New(Vec<Chunk>),
}
impl Draft {
    fn chunks(&self) -> &[Chunk] {
        match self {
            Self::Kept(p) => &p.chunks,
            Self::New(v) => v,
        }
    }
    fn underfull(&self) -> bool {
        matches!(self, Self::New(v) if v.len() < MIN)
    }
}

impl Manifest {
    /// Combined checksum of every entry, as stored in HEAD.
    pub(super) fn logical(&self) -> Hex<16> {
        Hex(self
            .pages
            .iter()
            .fold(0u128, |n, p| n.wrapping_add(p.sum))
            .to_be_bytes())
    }
    pub(super) fn chunks(&self) -> impl Iterator<Item = &Chunk> + '_ {
        self.pages.iter().flat_map(|p| p.chunks.iter())
    }
    /// Objects that hold the pages, with repetitions. The root itself is named by HEAD.
    pub(super) fn page_objects(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.pages.iter().map(|p| p.at.object)
    }
    // Index of the only page that can hold a position.
    fn page(&self, at: At) -> usize {
        self.pages
            .partition_point(|p| p.first() <= at)
            .saturating_sub(1)
    }
    pub(super) fn find(&self, at: At) -> Option<&Chunk> {
        let chunks = &self.pages.get(self.page(at))?.chunks;
        let i = chunks.binary_search_by_key(&at, Chunk::at).ok()?;
        Some(&chunks[i])
    }
    /// Entries of one key in prefix order.
    pub(super) fn key(&self, key: u64) -> impl Iterator<Item = &Chunk> + '_ {
        self.pages[self.page((key, 0))..]
            .iter()
            .take_while(move |p| p.at.key <= key)
            .flat_map(move |p| {
                let from = p.chunks.partition_point(|c| c.key < key);
                let to = p.chunks.partition_point(|c| c.key <= key);
                &p.chunks[from..to]
            })
    }

    /// Apply edits and serialize the pages that differ. Untouched pages keep
    /// their objects. Returns the next manifest and the objects to upload.
    pub(super) fn edit(&self, edits: Edits) -> Result<(Self, Vec<Upload>)> {
        let Edits { ranges, chunks } = edits;
        let mut drafts: Vec<Draft> = vec![];
        let mut push = |next: Draft| {
            if next.chunks().is_empty() {
                return;
            }
            if let Some(last) = drafts.last_mut() {
                let total = last.chunks().len() + next.chunks().len();
                if total <= MAX && (last.underfull() || next.underfull()) {
                    *last = Draft::New([last.chunks(), next.chunks()].concat());
                    return;
                }
            }
            drafts.push(next);
        };
        if self.pages.is_empty() {
            push(Draft::New(chunks));
        } else {
            for (i, page) in self.pages.iter().enumerate() {
                // The first and last page also take entries outside the
                // range that they cover today.
                let lo = if i == 0 { (0, 0) } else { page.first() };
                let hi = self.pages.get(i + 1).map(Page::first);
                let touched = ranges
                    .get(ranges.partition_point(|r| r.1 < lo))
                    .is_some_and(|r| hi.is_none_or(|hi| r.0 < hi));
                if !touched {
                    push(Draft::Kept(page.clone()));
                    continue;
                }
                let from = chunks.partition_point(|c| c.at() < lo);
                let to = hi.map_or(chunks.len(), |hi| chunks.partition_point(|c| c.at() < hi));
                let mut next: Vec<_> = page
                    .chunks
                    .iter()
                    .filter(|c| {
                        ranges
                            .get(ranges.partition_point(|r| r.1 < c.at()))
                            .is_none_or(|r| c.at() < r.0)
                    })
                    .chain(&chunks[from..to])
                    .cloned()
                    .collect();
                next.sort_unstable_by_key(Chunk::at);
                push(if next == *page.chunks {
                    Draft::Kept(page.clone())
                } else {
                    Draft::New(next)
                });
            }
        }
        let (mut pages, mut uploads) = (vec![], vec![]);
        let (mut object, mut data) = (Uuid::new_v4(), vec![]);
        for draft in drafts {
            let chunks = match draft {
                Draft::Kept(page) => {
                    pages.push(page);
                    continue;
                }
                Draft::New(chunks) => chunks,
            };
            let parts = if chunks.len() > MAX {
                chunks.len().div_ceil(FILL)
            } else {
                1
            };
            for part in 0..parts {
                let cut = |n| chunks.len() * n / parts;
                let part = chunks[cut(part)..cut(part + 1)].to_vec();
                if data.len() + part.len() * ENTRY > TARGET {
                    uploads.push((object, std::mem::take(&mut data)));
                    object = Uuid::new_v4();
                }
                let offset = data.len();
                part.iter().for_each(|c| c.encode(&mut data));
                pages.push(Page {
                    at: PageRef {
                        object,
                        digest: digest(&data[offset..]),
                        key: part[0].key,
                        prefix: part[0].prefix,
                        offset: offset as u32,
                        count: part.len() as u32,
                    },
                    sum: sum(&part),
                    chunks: Arc::new(part),
                });
            }
        }
        if !data.is_empty() {
            uploads.push((object, data));
        }
        Ok((Self { pages }, uploads))
    }

    pub(super) fn root(&self, database: &str, generation: u64, version: u64) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(generation.to_le_bytes());
        out.extend(version.to_le_bytes());
        out.extend(digest(database.as_bytes()));
        for page in &self.pages {
            let at = &page.at;
            out.extend(at.object.as_bytes());
            out.extend(at.digest);
            out.extend(at.key.to_le_bytes());
            out.extend(at.prefix.to_le_bytes());
            out.extend(at.offset.to_le_bytes());
            out.extend(at.count.to_le_bytes());
        }
        out
    }
}
const HEADER: usize = 56;
const REFERENCE: usize = 72;

fn decode_page(at: PageRef, bytes: &[u8]) -> Result<Page> {
    if digest(bytes) != at.digest || bytes.len() != at.count as usize * ENTRY {
        return Err(Error::Invalid);
    }
    let chunks = bytes
        .as_chunks::<ENTRY>()
        .0
        .iter()
        .map(|c| Chunk::decode(c))
        .collect::<Result<Vec<_>>>()?;
    if chunks.first().map(Chunk::at) != Some((at.key, at.prefix))
        || chunks.windows(2).any(|w| w[0].at() >= w[1].at())
    {
        return Err(Error::Invalid);
    }
    Ok(Page {
        sum: sum(&chunks),
        chunks: Arc::new(chunks),
        at,
    })
}

impl Repository {
    /// Load and validate the generation in HEAD, sharing the pages already
    /// held by an earlier one. Page objects are immutable, so an equal
    /// reference identifies content that was verified before.
    pub(super) async fn manifest(&self, h: &Head, held: Option<&Manifest>) -> Result<Manifest> {
        if h.generation == 0 {
            return Err(Error::Empty);
        }
        if Uuid::parse_str(&h.manifest).is_err() {
            return Err(Error::Invalid);
        }
        let bytes = self
            .store
            .get(&self.path(&h.manifest))
            .await?
            .bytes()
            .await?;
        if hash(&bytes) != h.digest {
            return Err(Error::Invalid);
        }
        let (header, refs) = bytes.split_at_checked(HEADER).ok_or(Error::Invalid)?;
        let mut f = Fields(header);
        if f.take()? != MAGIC
            || f.u64()? != h.generation
            || f.u64()? != h.version
            || f.take()? != digest(self.database.as_bytes())
            || refs.len() % REFERENCE != 0
        {
            return Err(Error::Invalid);
        }
        let held: HashMap<_, _> = held
            .into_iter()
            .flat_map(|m| &m.pages)
            .map(|p| ((p.at.object, p.at.offset), p))
            .collect();
        let mut pages: Vec<Option<Page>> = vec![];
        // Group what is missing by object, to merge neighbouring ranges.
        let mut missing: BTreeMap<Uuid, Vec<(usize, PageRef)>> = BTreeMap::new();
        for bytes in refs.as_chunks::<REFERENCE>().0 {
            let mut f = Fields(bytes);
            let at = PageRef {
                object: Uuid::from_bytes(f.take()?),
                digest: f.take()?,
                key: f.u64()?,
                prefix: f.u64()?,
                offset: f.u32()?,
                count: f.u32()?,
            };
            if at.count == 0 || at.range().end > TARGET as u64 {
                return Err(Error::Invalid);
            }
            let page = held.get(&(at.object, at.offset)).filter(|p| p.at == at);
            pages.push(page.copied().cloned());
            if page.is_none() {
                let i = pages.len() - 1;
                missing.entry(at.object).or_default().push((i, at));
            }
        }
        let mut jobs = futures::stream::iter(missing)
            .map(|(object, wanted)| async move {
                let ranges: Vec<_> = wanted.iter().map(|(_, at)| at.range()).collect();
                let path = self.path(&object.to_string());
                let parts = self.store.get_ranges(&path, &ranges).await?;
                if parts.len() != wanted.len() {
                    return Err(Error::Invalid);
                }
                wanted
                    .into_iter()
                    .zip(parts)
                    .map(|((i, at), bytes)| Ok((i, decode_page(at, &bytes)?)))
                    .collect::<Result<Vec<_>>>()
            })
            .buffer_unordered(TRANSFERS);
        while let Some(loaded) = jobs.try_next().await? {
            for (i, page) in loaded {
                pages[i] = Some(page);
            }
        }
        let pages: Vec<Page> = pages.into_iter().flatten().collect();
        let ordered = pages
            .windows(2)
            .all(|w| w[0].chunks.last().map(Chunk::at) < Some(w[1].first()));
        let manifest = Manifest { pages };
        if !ordered || manifest.logical() != h.logical {
            return Err(Error::Invalid);
        }
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn chunk(at: At, tag: u64) -> Chunk {
        let id = digest(&[at.0, at.1, tag].map(u64::to_le_bytes).concat());
        Chunk {
            key: at.0,
            prefix: at.1,
            kind: 0,
            card: 1,
            logical: id[..16].try_into().unwrap(),
            digest: id,
            segment: Uuid::nil(),
            offset: 0,
            len: 2,
        }
    }

    /// Random edits against a map. Checks content, order, lookups, page sizes,
    /// and that every page outside the edited ranges keeps its object.
    #[test]
    fn edits_match_a_map_and_keep_untouched_pages() {
        let mut state = 7u64;
        let mut random = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let mut oracle = BTreeMap::new();
        let mut manifest = Manifest::default();
        let (mut split, mut merged, mut kept) = (false, false, 0);
        for round in 0..600u64 {
            // Grow first, then mostly delete, so that pages split and merge.
            let growing = round < 300;
            let mut edits = Edits::default();
            let mut points: Vec<At> = (0..1 + random(12))
                .map(|_| (random(24), random(200)))
                .collect();
            points.sort_unstable();
            points.dedup();
            for (n, at) in points.into_iter().enumerate() {
                // Sometimes replace a whole key, as deletion does.
                let range = if n == 0 && random(6) == 0 {
                    ((at.0, 0), (at.0, u64::MAX))
                } else {
                    (at, at)
                };
                if edits.ranges.last().is_some_and(|r| r.1 >= range.0) {
                    continue;
                }
                oracle.retain(|k, _| *k < range.0 || *k > range.1);
                edits.ranges.push(range);
                let count = if range.0 == range.1 { 1 } else { random(300) };
                for i in 0..count {
                    let at = if count == 1 { at } else { (at.0, i) };
                    if growing || random(4) == 0 {
                        let c = chunk(at, round);
                        oracle.insert(at, c.clone());
                        edits.chunks.push(c);
                    }
                }
            }
            let ranges = edits.ranges.clone();
            let before = manifest.clone();
            let (next, uploads) = manifest.edit(edits).unwrap();
            manifest = next;
            assert!(manifest.chunks().eq(oracle.values()));
            assert_eq!(
                manifest.logical().0,
                sum(&oracle.values().cloned().collect::<Vec<_>>()).to_be_bytes()
            );
            for key in 0..25 {
                assert!(manifest
                    .key(key)
                    .eq(oracle.range((key, 0)..=(key, u64::MAX)).map(|(_, c)| c)));
            }
            let probe = (random(25), random(300));
            assert!(manifest.find(probe) == oracle.get(&probe));
            let same = |a: &Page| manifest.pages.iter().any(|b| a.at == b.at);
            // Every page is stored exactly where its reference points.
            for page in &manifest.pages {
                if let Some((_, data)) = uploads.iter().find(|(id, _)| *id == page.at.object) {
                    let r = page.at.range();
                    let bytes = &data[r.start as usize..r.end as usize];
                    let stored = decode_page(page.at.clone(), bytes).unwrap();
                    assert!(stored.chunks == page.chunks && stored.sum == page.sum);
                }
            }
            assert!(uploads.len() <= 1);
            for page in &manifest.pages {
                assert!((1..=MAX).contains(&page.chunks.len()));
            }
            for (i, page) in before.pages.iter().enumerate() {
                // Only an edit in range, or a merge from a neighbour, may
                // replace a page.
                let near = |j: usize| {
                    before.pages.get(j).is_some_and(|p| {
                        let lo = if j == 0 { (0, 0) } else { p.first() };
                        let hi = before.pages.get(j + 1).map(Page::first);
                        ranges
                            .iter()
                            .any(|r| r.1 >= lo && hi.is_none_or(|hi| r.0 < hi))
                    })
                };
                if !(near(i) || near(i + 1) || (i > 0 && near(i - 1))) {
                    assert!(same(page));
                    kept += 1;
                }
            }
            split |= manifest.pages.len() > before.pages.len();
            merged |= manifest.pages.len() < before.pages.len();
        }
        assert!(split && merged && kept > 100);
        // Rewriting identical content uploads nothing.
        let all = Edits {
            ranges: vec![((0, 0), (u64::MAX, u64::MAX))],
            chunks: manifest.chunks().cloned().collect(),
        };
        assert!(manifest.edit(all).unwrap().1.is_empty());
    }
}
