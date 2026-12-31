//! Remember which chunks changed since the last publication, so that the next
//! one can skip the rest of the database. The record only ever narrows a scan.
//! When it does not reach back to the published version, after a takeover or
//! once it has grown too large, the publication scans everything instead.
//!
//! The caller must record every mutation before a snapshot can contain it.
use super::wal::Change;
use std::collections::HashMap;

/// Above this many entries a full scan is preferable to more memory.
const LIMIT: usize = 1 << 20;

enum Touched {
    /// Prefixes with the last version that changed each.
    Chunks(HashMap<u64, u64>),
    /// The whole key was replaced or deleted. Later changes to the key only
    /// advance the version.
    Key(u64),
}

pub(super) struct Changes {
    /// Every change after this version is recorded.
    since: u64,
    keys: HashMap<u64, Touched>,
    entries: usize,
    limit: usize,
}
impl Changes {
    pub(super) fn new(since: u64) -> Self {
        Self {
            since,
            keys: HashMap::new(),
            entries: 0,
            limit: LIMIT,
        }
    }
    pub(super) fn record(&mut self, version: u64, changes: &[Change]) {
        for change in changes {
            let (key, prefix) = match *change {
                Change::Insert(k, v) | Change::Remove(k, v) => (k, Some(v >> 16)),
                Change::Delete(k) | Change::Store(k, _) => (k, None),
            };
            let touched = self
                .keys
                .entry(key)
                .or_insert_with(|| Touched::Chunks(HashMap::new()));
            match (&mut *touched, prefix) {
                (Touched::Chunks(m), Some(prefix)) => {
                    if m.insert(prefix, version).is_none() {
                        self.entries += 1;
                    }
                }
                (Touched::Key(at), _) => *at = version,
                (Touched::Chunks(m), None) => {
                    self.entries = self.entries - m.len() + 1;
                    *touched = Touched::Key(version);
                }
            }
        }
        if self.entries > self.limit {
            *self = Self {
                limit: self.limit,
                ..Self::new(version)
            };
        }
    }
    /// Sorted chunks and whole keys changed after a version. None if the
    /// record starts later than that.
    pub(super) fn after(&self, version: u64) -> Option<Vec<(u64, Option<u64>)>> {
        if version < self.since {
            return None;
        }
        let mut out = vec![];
        for (&key, touched) in &self.keys {
            match touched {
                Touched::Key(at) if *at > version => out.push((key, None)),
                Touched::Key(_) => {}
                Touched::Chunks(m) => out.extend(
                    m.iter()
                        .filter(|(_, at)| **at > version)
                        .map(|(&prefix, _)| (key, Some(prefix))),
                ),
            }
        }
        out.sort_unstable();
        Some(out)
    }
    /// Drop what a successful publication covered.
    pub(super) fn forget(&mut self, version: u64) {
        if version <= self.since {
            return;
        }
        self.since = version;
        self.keys.retain(|_, touched| match touched {
            Touched::Key(at) => *at > version,
            Touched::Chunks(m) => {
                m.retain(|_, at| *at > version);
                !m.is_empty()
            }
        });
        self.entries = self
            .keys
            .values()
            .map(|t| match t {
                Touched::Key(_) => 1,
                Touched::Chunks(m) => m.len(),
            })
            .sum();
    }
}

#[cfg(test)]
mod tests {
    use super::{Change::*, *};

    #[test]
    fn covers_every_later_change_or_admits_that_it_cannot() {
        let mut c = Changes::new(5);
        assert_eq!(c.after(4), None);
        assert_eq!(c.after(5), Some(vec![]));
        c.record(6, &[Insert(1, 1), Insert(1, 65536), Remove(2, 3)]);
        c.record(7, &[Insert(1, 2), Delete(2), Insert(2, 9)]);
        let all = vec![(1, Some(0)), (1, Some(1)), (2, None)];
        assert_eq!(c.after(5), Some(all));
        assert_eq!(c.after(6), Some(vec![(1, Some(0)), (2, None)]));
        // A change that a newer commit added survives an older publication.
        c.forget(6);
        assert_eq!(c.after(5), None);
        assert_eq!(c.after(6), Some(vec![(1, Some(0)), (2, None)]));
        assert_eq!(c.entries, 2);
        c.forget(7);
        assert_eq!((c.after(7), c.entries), (Some(vec![]), 0));
        // A later change to a replaced key must outlive the replacement.
        c.record(8, &[Delete(3)]);
        c.record(9, &[Insert(3, 1)]);
        assert_eq!(c.after(8), Some(vec![(3, None)]));
        c.forget(9);
        c.limit = 2;
        c.record(10, &[Insert(1, 0), Insert(2, 0), Insert(3, 0)]);
        assert_eq!((c.after(9), c.after(10)), (None, Some(vec![])));
        c.record(11, &[Insert(4, 0)]);
        assert_eq!(c.after(10), Some(vec![(4, Some(0))]));
    }
}
