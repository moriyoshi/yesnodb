//! Conditional batches: `insert_if_absent`, `remove_if_present` and
//! `take_first_absent`, all or nothing across shards, and routing by a key
//! mask so related keys commit on one shard.
//!
//! Asked for by an external seat-reservation benchmark on 2026-12-01: a hold
//! and a confirm each cost two commit rounds and a compensation saga without
//! them. The properties here are the ones that consumer relies on, so each is
//! stated against the public API rather than the implementation.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};

use yesno_core::{CodecError, Db, DbOptions};

struct CleanDir(PathBuf);

impl CleanDir {
    fn new(tag: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!("yesno-cond-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        CleanDir(p)
    }
}

impl Drop for CleanDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn opts(shards: usize) -> DbOptions {
    DbOptions {
        shards,
        ..Default::default()
    }
}

fn set(db: &Db, key: u64) -> BTreeSet<u64> {
    db.snapshot().unwrap().load(key).unwrap().iter().collect()
}

/// Two keys on different shards, asked of the database rather than guessed.
fn keys_on_two_shards(db: &Db) -> (u64, u64) {
    let a = 1u64;
    let b = (2..10_000u64)
        .find(|&k| db.shard_of(k) != db.shard_of(a))
        .unwrap();
    (a, b)
}

#[test]
fn a_failed_condition_applies_nothing_and_names_every_failed_row() {
    let dir = CleanDir::new("fail-all");
    let db = Db::open_with(&dir.0, opts(4)).unwrap();
    let (a, b) = keys_on_two_shards(&db);
    db.insert(a, 5).unwrap();
    db.insert(b, 9).unwrap();
    let before = db.visible();

    let mut batch = db.batch();
    batch
        .insert(a, 100) // row 0: plain, must not land
        .insert_if_absent(a, 5) // row 1: fails, 5 is present
        .insert_if_absent(b, 6) // row 2: holds
        .remove_if_present(b, 7) // row 3: fails, 7 is absent
        .remove_if_present(b, 9); // row 4: holds
    let err = batch.commit().expect_err("two rows do not hold");
    assert_eq!(err, CodecError::PreconditionFailed { rows: vec![1, 3] });

    assert_eq!(
        db.visible(),
        before,
        "a failed batch must not take a version"
    );
    assert_eq!(
        set(&db, a),
        BTreeSet::from([5]),
        "nothing on shard A applied"
    );
    assert_eq!(
        set(&db, b),
        BTreeSet::from([9]),
        "nothing on shard B applied"
    );
}

#[test]
fn a_batch_whose_conditions_hold_applies_across_shards_as_one_commit() {
    let dir = CleanDir::new("hold-all");
    let db = Db::open_with(&dir.0, opts(4)).unwrap();
    let (a, b) = keys_on_two_shards(&db);
    db.insert(b, 9).unwrap();

    let mut batch = db.batch();
    batch
        .insert_if_absent(a, 5)
        .remove_if_present(b, 9)
        .insert(a, 6);
    let committed = batch.commit().unwrap();
    assert_eq!(committed.shards, 2);
    assert_eq!(set(&db, a), BTreeSet::from([5, 6]));
    assert!(set(&db, b).is_empty());
}

#[test]
fn a_take_chooses_the_lowest_free_ordinals_and_mirrors_them() {
    let dir = CleanDir::new("take");
    let db = Db::open_with(&dir.0, opts(4)).unwrap();
    let (taken_key, hold_key) = keys_on_two_shards(&db);
    for o in [10, 11, 13] {
        db.insert(taken_key, o).unwrap();
    }

    let mut batch = db.batch();
    batch
        .insert(taken_key, 12) // row 0: the batch's own insert counts as taken
        .take_first_absent(taken_key, 10, 20, 3, Some(hold_key)); // row 1
    let outcome = batch.commit_outcome().unwrap();
    assert_eq!(outcome.taken, vec![(1, vec![14, 15, 16])]);
    assert_eq!(
        set(&db, taken_key),
        BTreeSet::from([10, 11, 12, 13, 14, 15, 16])
    );
    assert_eq!(set(&db, hold_key), BTreeSet::from([14, 15, 16]));
}

#[test]
fn a_take_that_finds_too_few_free_fails_the_whole_batch() {
    let dir = CleanDir::new("take-short");
    let db = Db::open_with(&dir.0, opts(4)).unwrap();
    let (taken_key, other) = keys_on_two_shards(&db);
    db.insert_range(taken_key, 0, 8).unwrap();

    let mut batch = db.batch();
    batch
        .insert(other, 1) // row 0
        .take_first_absent(taken_key, 0, 9, 2, None); // row 1: only 9 is free
    let err = batch.commit_outcome().expect_err("one free, two asked");
    assert_eq!(err, CodecError::PreconditionFailed { rows: vec![1] });
    assert!(
        set(&db, other).is_empty(),
        "the plain row must not land either"
    );
}

#[test]
fn a_take_spans_chunks() {
    let dir = CleanDir::new("take-chunks");
    let db = Db::open_with(&dir.0, opts(2)).unwrap();
    let edge = 65_536u64;
    db.insert_range(1, edge - 3, edge - 1).unwrap();
    let mut batch = db.batch();
    batch.take_first_absent(1, edge - 3, edge + 10, 2, None);
    let outcome = batch.commit_outcome().unwrap();
    assert_eq!(outcome.taken, vec![(0, vec![edge, edge + 1])]);
}

/// The last chunk has no representable next base. Once the lowest ordinal
/// is occupied a scan must stay inside the requested interval, even when
/// there are too few free ordinals to satisfy the take.
#[test]
fn a_take_at_the_ordinal_ceiling_stays_in_range() {
    let dir = CleanDir::new("take-ceiling");
    let db = Db::open_with(&dir.0, opts(2)).unwrap();
    let (key, mirror) = keys_on_two_shards(&db);
    let hi = yesno_core::ORDINAL_MAX;
    let lo = hi - 4;
    let mut occupied = BTreeSet::from([lo, lo + 2]);
    for &o in &occupied {
        db.insert(key, o).unwrap();
    }
    let free: Vec<_> = (lo..=hi).filter(|o| !occupied.contains(o)).collect();
    let mut batch = db.batch();
    batch.take_first_absent(key, lo, hi, 3, Some(mirror));
    let outcome = batch.commit_outcome().unwrap();
    assert_eq!(outcome.taken, vec![(0, free.clone())]);
    occupied.extend(&free);
    assert_eq!(set(&db, key), occupied);
    assert_eq!(set(&db, mirror), free.into_iter().collect());

    let before = db.visible();
    let mut batch = db.batch();
    batch
        .insert(mirror, 1)
        .take_first_absent(key, lo, hi, 1, None);
    assert_eq!(
        batch.commit_outcome().unwrap_err(),
        CodecError::PreconditionFailed { rows: vec![1] }
    );
    assert_eq!(db.visible(), before);
    assert_eq!(set(&db, key), occupied);
    assert!(!set(&db, mirror).contains(&1));
}

/// The property the whole feature exists for: racing claims of one ordinal
/// cannot both succeed, and racing takes from one range never hand out an
/// ordinal twice.
#[test]
fn racing_claims_never_both_succeed() {
    let dir = CleanDir::new("race");
    let db = Arc::new(Db::open_with(&dir.0, opts(4)).unwrap());
    const THREADS: usize = 8;

    // Every thread claims the same 50 seats, one batch each.
    let barrier = Arc::new(Barrier::new(THREADS));
    let winners: Vec<bool> = (0..THREADS)
        .map(|_| {
            let (db, barrier) = (db.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                let mut batch = db.batch();
                for seat in 0..50u64 {
                    batch.insert_if_absent(7, seat);
                }
                batch.commit().is_ok()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert_eq!(
        winners.iter().filter(|&&w| w).count(),
        1,
        "exactly one claim wins"
    );

    // Every thread takes 3 seats at a time from a 100-seat section until it
    // runs out; no seat may be handed out twice.
    let barrier = Arc::new(Barrier::new(THREADS));
    let handed: Vec<Vec<u64>> = (0..THREADS)
        .map(|t| {
            let (db, barrier) = (db.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                let mut mine = Vec::new();
                loop {
                    let mut batch = db.batch();
                    batch.take_first_absent(8, 0, 99, 3, Some(1_000 + t as u64));
                    match batch.commit_outcome() {
                        Ok(outcome) => mine.extend(outcome.taken[0].1.iter().copied()),
                        Err(CodecError::PreconditionFailed { .. }) => break,
                        Err(e) => panic!("{e}"),
                    }
                }
                mine
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    let all: Vec<u64> = handed.iter().flatten().copied().collect();
    let distinct: BTreeSet<u64> = all.iter().copied().collect();
    assert_eq!(all.len(), distinct.len(), "a seat was handed out twice");
    assert_eq!(all.len(), 99, "33 takes of 3 fit in 100 seats");
    assert_eq!(set(&db, 8), distinct);
    for (t, mine) in handed.iter().enumerate() {
        assert_eq!(&set(&db, 1_000 + t as u64), &mine.iter().copied().collect());
    }
}

#[test]
fn conditional_results_survive_a_reopen() {
    let dir = CleanDir::new("reopen");
    {
        let db = Db::open_with(&dir.0, opts(4)).unwrap();
        let mut batch = db.batch();
        batch
            .insert_if_absent(3, 1)
            .take_first_absent(3, 0, 10, 2, Some(4));
        let outcome = batch.commit_outcome().unwrap();
        assert_eq!(outcome.taken, vec![(1, vec![0, 2])]);
    }
    let db = Db::open_with(&dir.0, opts(4)).unwrap();
    assert_eq!(set(&db, 3), BTreeSet::from([0, 1, 2]));
    assert_eq!(set(&db, 4), BTreeSet::from([0, 2]));
}

/// Keys that agree on the masked bits share a shard, so a batch over them is
/// one single-shard commit, and the mask is part of the database: reopening
/// with default options routes the same way.
#[test]
fn a_route_mask_puts_related_keys_on_one_shard_and_persists() {
    let dir = CleanDir::new("affinity");
    // kind:8 | event:24 | sub:32, grouped by event.
    let mask = 0x00FF_FFFF_0000_0000u64;
    let key = |kind: u64, event: u64, sub: u64| (kind << 56) | (event << 32) | sub;
    {
        let db = Db::open_with(
            &dir.0,
            DbOptions {
                shards: 8,
                route_mask: mask,
                ..Default::default()
            },
        )
        .unwrap();
        for event in 0..64u64 {
            let shard = db.shard_of(key(0, event, 0));
            for (kind, sub) in [(1, 0), (2, 7), (3, 12_345), (255, u32::MAX as u64)] {
                assert_eq!(db.shard_of(key(kind, event, sub)), shard);
            }
        }
        let spread: BTreeSet<usize> = (0..64u64).map(|e| db.shard_of(key(0, e, 0))).collect();
        assert!(spread.len() > 1, "events still spread across shards");

        let mut batch = db.batch();
        batch
            .insert_if_absent(key(1, 42, 0), 5)
            .take_first_absent(key(1, 42, 1), 0, 99, 2, Some(key(2, 42, 7)))
            .insert(key(3, 42, 9), 1);
        assert_eq!(batch.commit_outcome().unwrap().committed.shards, 1);
    }
    // Reopened without saying anything about the mask.
    let db = Db::open_with(&dir.0, opts(8)).unwrap();
    assert_eq!(db.shard_of(key(1, 42, 0)), db.shard_of(key(3, 42, 9)));
    assert_eq!(set(&db, key(1, 42, 0)), BTreeSet::from([5]));
    assert_eq!(set(&db, key(2, 42, 7)), BTreeSet::from([0, 1]));
}
