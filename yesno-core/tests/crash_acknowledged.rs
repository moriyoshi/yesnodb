//! **A commit that returned `Ok` survives a crash, and a batch is all or
//! nothing**, checked under concurrent commits across shards.
//!
//! # Why this file exists
//!
//! On 2026-12-01 a commit was found to return `Ok` while a lower version on
//! another shard was not yet durable, and recovery, which keeps only the
//! consecutive prefix of resolved versions, then discarded it. Nothing in the
//! suite could have seen that:
//!
//! * `crash_matrix.rs` cuts and corrupts the WAL at every byte, and
//!   `durability.rs` truncates logs, but only **after** the writers stopped.
//!   A crash image of a quiet database cannot contain a commit that was
//!   acknowledged while another was in flight.
//! * No test connected **what a caller was told** to **what survives**. They
//!   checked that recovery is self-consistent, which it was.
//! * The guarantee lived in prose (`wal::recover`), and a test elsewhere
//!   asserted the opposite behaviour as intended.
//!
//! So this test states the property and nothing about the mechanism. Committers
//! run; at a moment chosen without regard to what they are doing, the image is
//! taken as a crash would leave it, each shard's log kept only through its
//! durable end. Every batch acknowledged before that moment must be fully
//! present after recovery, and every batch attempted must be fully present or
//! fully absent.
//!
//! The order of the capture is what makes it sound. The acknowledged set is
//! read **first**, the durable ends **second**: a batch that returned was
//! durable when it returned, and durable ends only grow, so every acknowledged
//! batch's own records are inside the image. What can be outside it is a lower
//! version on another shard, which is exactly the case under test.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use yesno_core::{Db, DbOptions};

struct CleanDir(PathBuf);

impl CleanDir {
    fn new(tag: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!("yesno-ackcrash-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        CleanDir(p)
    }
}

impl Drop for CleanDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const SHARDS: usize = 4;
const THREADS: u64 = 8;
const ROUNDS: u64 = 24;

fn opts() -> DbOptions {
    DbOptions {
        shards: SHARDS,
        // No checkpoints: the data files then do not change under the copy,
        // and each log is one generation.
        policy: yesno_core::checkpoint::CheckpointPolicy {
            dirty_bytes: usize::MAX,
            max_dirty_bytes: usize::MAX,
            wal_bytes: u64::MAX,
            interval_secs: u64::MAX,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// One batch: an id and the `( key, ordinal )` pairs it inserts. Ordinals are
/// unique across the run, so presence after recovery names the batch exactly.
#[derive(Clone, Debug)]
struct Batch {
    id: u64,
    writes: Vec<(u64, u64)>,
}

/// The directory as a crash at this instant could leave it: every file, with
/// each shard's log cut to its durable end.
fn crash_image(dir: &Path, image: &Path, durable_ends: &[u64]) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        assert!(
            !name.to_string_lossy().contains(".wal."),
            "a sealed generation appeared; this test assumes no checkpoint ran"
        );
        if entry.file_type().unwrap().is_file() {
            std::fs::copy(entry.path(), image.join(&name)).unwrap();
        }
    }
    for (s, &end) in durable_ends.iter().enumerate() {
        let log = image.join(format!("shard-{s:04}.wal"));
        let bytes = std::fs::read(&log).unwrap();
        let base = yesno_core::wal::Record::peek_lsn(&bytes).unwrap_or(0);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&log)
            .unwrap()
            .set_len(end - base)
            .unwrap();
    }
}

#[test]
fn every_acknowledged_commit_survives_a_crash_taken_mid_flight() {
    for round in 0..ROUNDS {
        let dir = CleanDir::new(&format!("live-{round}"));
        let image = CleanDir::new(&format!("image-{round}"));
        let db = Arc::new(Db::open_with(&dir.0, opts()).unwrap());
        let attempted: Arc<Mutex<Vec<Batch>>> = Arc::default();
        let acked: Arc<Mutex<Vec<Batch>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));

        let committers: Vec<_> = (0..THREADS)
            .map(|t| {
                let (db, attempted, acked, stop) =
                    (db.clone(), attempted.clone(), acked.clone(), stop.clone());
                std::thread::spawn(move || {
                    let mut x = 0x9e37_79b9_7f4a_7c15u64 ^ ((round << 8) | (t + 1));
                    let mut n = 0u64;
                    while !stop.load(Ordering::Relaxed) {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        let width = if x & 1 == 0 { 1 } else { 3 };
                        let writes: Vec<(u64, u64)> = (0..width)
                            .map(|i| {
                                n += 1;
                                ((x >> (8 + 6 * i)) % 64, (t << 40) | n)
                            })
                            .collect();
                        let batch = Batch {
                            id: (t << 40) | n,
                            writes,
                        };
                        attempted.lock().unwrap().push(batch.clone());
                        let mut b = db.batch();
                        for &(k, o) in &batch.writes {
                            b.insert(k, o);
                        }
                        if b.commit().is_ok() {
                            acked.lock().unwrap().push(batch);
                        }
                    }
                })
            })
            .collect();

        // Some commits acknowledged first, then a varying delay: a fixed sleep
        // alone was too short under a loaded gate, where the first commits each
        // zero-fill and sync a fresh log before returning, and round 15's 5 ms
        // left nothing acknowledged to check.
        let started = std::time::Instant::now();
        while acked.lock().unwrap().len() < 8 {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(60),
                "round {round}: no commit was acknowledged within a minute"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        std::thread::sleep(std::time::Duration::from_millis(5 + (round * 7) % 35));
        let acked_before = acked.lock().unwrap().clone();
        let ends = db.wal_durable_ends_for_test();
        crash_image(&dir.0, &image.0, &ends);

        stop.store(true, Ordering::Relaxed);
        for c in committers {
            c.join().unwrap();
        }
        drop(db);
        let attempted = attempted.lock().unwrap().clone();
        assert!(
            !acked_before.is_empty(),
            "round {round}: nothing committed before the crash"
        );

        let recovered = Db::open_with(&image.0, opts()).unwrap();
        let snap = recovered.snapshot().unwrap();
        for batch in &acked_before {
            for &(k, o) in &batch.writes {
                assert!(
                    snap.contains(k, o).unwrap(),
                    "round {round}: batch {:#x} returned Ok before the crash and ({k}, {o:#x}) \
                     is missing after recovery",
                    batch.id
                );
            }
        }
        for batch in &attempted {
            let present = batch
                .writes
                .iter()
                .filter(|&&(k, o)| snap.contains(k, o).unwrap())
                .count();
            assert!(
                present == 0 || present == batch.writes.len(),
                "round {round}: batch {:#x} is partly present after recovery, {present} of {}",
                batch.id,
                batch.writes.len()
            );
        }
    }
}
