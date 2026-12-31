use object_store::{memory::InMemory, path::Path, ObjectStoreExt};
use std::sync::Arc;
use yesno_core::Db;
use yesno_object::{Error, Repository};

async fn read(store: &InMemory, path: &Path) -> Vec<u8> {
    let bytes = store.get(path).await.unwrap().bytes().await.unwrap();
    bytes.to_vec()
}
fn object(id: &[u8]) -> Path {
    let id = uuid::Uuid::from_slice(id).unwrap();
    Path::from("shared/objects-v1").join(id.to_string())
}
/// The object holding the first manifest page, with that page's byte length,
/// and the first payload segment. Root references are 72 bytes after a 56 byte
/// header, and entries are 96 bytes with the segment at 64.
async fn layout(store: &InMemory) -> (Path, usize, Path) {
    let head = read(store, &Path::from("shared/HEAD")).await;
    let head: serde_json::Value = serde_json::from_slice(&head).unwrap();
    let root = Path::from("shared/objects-v1").join(head["manifest"].as_str().unwrap());
    let root = read(store, &root).await;
    let pages = object(&root[56..72]);
    assert_eq!(&root[120..124], [0; 4]);
    let count = u32::from_le_bytes(root[124..128].try_into().unwrap());
    let segment = object(&read(store, &pages).await[64..80]);
    (pages, count as usize * 96, segment)
}

fn repo(store: &Arc<InMemory>) -> Repository {
    Repository::new(store.clone(), Path::from("shared"), "test".into())
}

#[tokio::test]
async fn publication_fences_competing_creates_updates_and_rollback() {
    let store = Arc::new(InMemory::new());
    let r = repo(&store);
    let mut first = r.publisher(1).await.unwrap();
    assert!(matches!(r.publisher(1).await, Err(Error::Stale)));
    assert!(matches!(r.reader().await, Err(Error::Empty)));
    let db = Db::new();
    let empty = db.snapshot().unwrap();
    db.insert(7, 41).unwrap();
    let snap = db.snapshot().unwrap();
    let stats = first.publish(&snap).await.unwrap();
    assert_eq!(stats.generation, 1);
    assert!(stats.bytes > 0);

    assert!(matches!(first.publish(&empty).await, Err(Error::Stale)));
    let mut second = r.publisher(2).await.unwrap();
    assert!(first.publish(&snap).await.is_err());
    second.publish(&snap).await.unwrap();
    assert!(first.publish(&snap).await.is_err());
    assert!(matches!(r.publisher(1).await, Err(Error::Stale)));
    let head = store
        .get(&Path::from("shared/HEAD"))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let h: serde_json::Value = serde_json::from_slice(&head).unwrap();
    assert_eq!(h["generation"], 2);
    let (_, _, segment) = layout(&store).await;
    assert_eq!(store.head(&segment).await.unwrap().size, stats.bytes);
}

#[tokio::test]
async fn pinned_reads_survive_refresh_and_failed_manifest_load() {
    let store = Arc::new(InMemory::new());
    let r = repo(&store);
    assert!(matches!(r.reader().await, Err(Error::Empty)));
    let mut w = r.publisher(1).await.unwrap();
    let db = Db::new();
    let mut vals: Vec<_> = (0..6000).map(|i| 3 * i).collect();
    vals.extend([65536, 65538, u64::MAX - 1]);
    db.insert_many(1, &vals).unwrap();
    db.insert_range(2, 0, 65536).unwrap();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    let mut reader = r.reader().await.unwrap();
    let old = reader.snapshot();
    assert!(!reader.refresh().await.unwrap());
    assert_eq!(old.keys().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(old.cardinality(1), vals.len() as u64);
    assert_eq!(
        old.load(2).await.unwrap(),
        db.snapshot().unwrap().load(2).unwrap()
    );
    db.remove(1, 65538).unwrap();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    assert!(reader.refresh().await.unwrap());
    assert!(!reader.snapshot().contains(1, 65538).await.unwrap());
    assert_eq!(old.load(1).await.unwrap().iter().collect::<Vec<_>>(), vals);
    assert!(old.load(3).await.unwrap().is_empty());
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    let head = store
        .get(&Path::from("shared/HEAD"))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let h: serde_json::Value = serde_json::from_slice(&head).unwrap();
    store
        .put(
            &Path::from("shared/objects-v1").join(h["manifest"].as_str().unwrap()),
            "bad".into(),
        )
        .await
        .unwrap();
    assert!(matches!(reader.refresh().await, Err(Error::Invalid)));
    assert_eq!(reader.snapshot().generation(), 2);
}

#[tokio::test(start_paused = true)]
async fn automatic_refresh_is_shared_and_fails_closed_on_expiry() {
    use std::time::Duration;
    let store = Arc::new(InMemory::new());
    let r = repo(&store);
    let db = Db::new();
    let mut w = r.publisher(5).await.unwrap();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    let reader = r.refreshing(Duration::from_millis(10)).await.unwrap();
    let old = reader.snapshot().await.unwrap();
    db.insert(1, 2).unwrap();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    tokio::time::advance(Duration::from_millis(15)).await;
    let (a, b) = tokio::join!(reader.snapshot(), reader.snapshot());
    let current = a.unwrap();
    assert!(Arc::ptr_eq(&current, &b.unwrap()));
    assert!(current.contains(1, 2).await.unwrap());
    assert!(!old.contains(1, 2).await.unwrap());
    store
        .put(&Path::from("shared/HEAD"), "damaged".into())
        .await
        .unwrap();
    tokio::time::advance(Duration::from_millis(15)).await;
    assert!(reader.snapshot().await.is_err());
}

#[tokio::test]
async fn one_changed_prefix_reuses_the_others_and_deletion_costs_no_payload() {
    let store = Arc::new(InMemory::new());
    let r = repo(&store);
    let mut w = r.publisher(1).await.unwrap();
    let db = Db::new();
    db.insert_many(3, &[1, 2, 3, 4, 5, 65536]).unwrap();
    db.insert(9, 7).unwrap();
    let initial = w.publish(&db.snapshot().unwrap()).await.unwrap();
    assert_eq!(w.publish(&db.snapshot().unwrap()).await.unwrap().bytes, 0);
    db.insert(3, 65537).unwrap();
    let changed = w.publish(&db.snapshot().unwrap()).await.unwrap();
    assert!(changed.bytes > 0 && changed.bytes < initial.bytes);
    db.remove(9, 7).unwrap();
    assert_eq!(w.publish(&db.snapshot().unwrap()).await.unwrap().bytes, 0);
    let v = r.reader().await.unwrap().snapshot();
    assert_eq!(v.keys().collect::<Vec<_>>(), [3]);
    assert_eq!(
        v.load(3).await.unwrap(),
        db.snapshot().unwrap().load(3).unwrap()
    );
}

#[tokio::test]
async fn independent_readers_share_bounded_immutable_segments() {
    let store = Arc::new(InMemory::new());
    let r = repo(&store).with_cache(4 << 20);
    let db = Db::new();
    db.insert_many(5, &[10, 20, 65536, 65537]).unwrap();
    let mut w = r.publisher(1).await.unwrap();
    let size = w.publish(&db.snapshot().unwrap()).await.unwrap().bytes;
    let a = r.reader().await.unwrap().snapshot();
    let b = r.reader().await.unwrap().snapshot();
    assert_eq!(a.cardinality(5), 4);
    assert_eq!(r.cache_stats().await, (0, 0));
    let (x, y) = tokio::join!(a.load(5), b.contains(5, 65537));
    assert_eq!(x.unwrap().len(), 4);
    assert!(y.unwrap());
    assert_eq!(r.cache_stats().await, (size as usize, 1));
    let cold = repo(&store).with_cache(0);
    assert!(cold
        .reader()
        .await
        .unwrap()
        .snapshot()
        .contains(5, 20)
        .await
        .unwrap());
    assert_eq!(cold.cache_stats().await, (0, 1));
}

#[tokio::test(start_paused = true)]
async fn compaction_and_sweep_preserve_pins_and_later_publications() {
    let store = Arc::new(InMemory::new());
    let r = repo(&store).with_cache(0);
    let mut w = r.publisher(1).await.unwrap();
    let db = Db::new();
    db.insert(1, 42).unwrap();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    let pinned = r.reader().await.unwrap().snapshot();
    w.compact(&db.snapshot().unwrap()).await.unwrap();
    let sweep = w.mark().await.unwrap();
    // The old segment, manifest pages and root.
    assert_eq!(sweep.candidates(), 3);
    db.insert(2, 41).unwrap();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    assert!(pinned.contains(1, 42).await.unwrap());
    assert_eq!(sweep.reclaim().await.unwrap(), 3);
    assert!(matches!(pinned.contains(1, 42).await, Err(Error::Expired)));
    let fresh = r.reader().await.unwrap().snapshot();
    assert!(fresh.contains(1, 42).await.unwrap());
    assert!(fresh.contains(2, 41).await.unwrap());
}

#[tokio::test]
async fn same_version_reencoding_is_allowed_but_divergence_is_fenced() {
    let store = Arc::new(InMemory::new());
    let mut w = repo(&store).publisher(1).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(dir.path()).unwrap();
    let values: Vec<_> = (1..3001).collect();
    db.insert_many(1, &values).unwrap();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    db.checkpoint().unwrap();
    db.prune();
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    let foreign = Db::new();
    foreign.insert(1, 3).unwrap();
    assert!(matches!(
        w.compact(&foreign.snapshot().unwrap()).await,
        Err(Error::Stale)
    ));
}

#[tokio::test]
async fn damaged_objects_are_never_cached_or_collected_as_a_valid_base() {
    let store = Arc::new(InMemory::new());
    let r = repo(&store);
    let db = Db::new();
    db.insert(1, 42).unwrap();
    let mut w = r.publisher(1).await.unwrap();
    assert!(matches!(w.mark().await, Err(Error::Empty)));
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    let v = r.reader().await.unwrap().snapshot();
    let h = Path::from("shared/HEAD");
    let (_, _, segment) = layout(&store).await;
    let good = store.get(&segment).await.unwrap().bytes().await.unwrap();
    store
        .put(&segment, vec![0; good.len()].into())
        .await
        .unwrap();
    assert!(matches!(v.load(1).await, Err(Error::Invalid)));
    store.put(&segment, good.into()).await.unwrap();
    assert!(v.contains(1, 42).await.unwrap());
    store.delete(&segment).await.unwrap();
    assert!(matches!(w.mark().await, Err(Error::Invalid)));
    w.compact(&db.snapshot().unwrap()).await.unwrap();
    store.delete(&h).await.unwrap();
    assert!(matches!(r.publisher(2).await, Err(Error::Invalid)));
}

#[tokio::test(start_paused = true)]
async fn background_refresh_remembers_takeover_and_refuses_rollback() {
    use std::time::Duration;
    let store = Arc::new(InMemory::new());
    let r = repo(&store);
    let db = Db::new();
    let mut writer = r.publisher(1).await.unwrap();
    writer.publish(&db.snapshot().unwrap()).await.unwrap();
    let auto = r.refreshing(Duration::from_secs(4)).await.unwrap();
    db.insert(1, 2).unwrap();
    writer.publish(&db.snapshot().unwrap()).await.unwrap();
    tokio::time::advance(Duration::from_millis(3100)).await;
    assert_eq!(auto.snapshot().await.unwrap().generation(), 1);
    tokio::task::yield_now().await;
    assert_eq!(auto.snapshot().await.unwrap().generation(), 2);
    let mut manual = r.reader().await.unwrap();
    let path = Path::from("shared/HEAD");
    let prior = store.get(&path).await.unwrap().bytes().await.unwrap();
    r.publisher(2).await.unwrap();
    assert!(!manual.refresh().await.unwrap());
    store.put(&path, prior.into()).await.unwrap();
    assert!(matches!(manual.refresh().await, Err(Error::Stale)));
}

#[tokio::test]
async fn damaged_or_swapped_pages_are_refused_and_compaction_repairs_them() {
    let store = Arc::new(InMemory::new());
    let r = repo(&store);
    let db = Db::new();
    let mut w = r.publisher(1).await.unwrap();
    for key in 0..1000 {
        db.insert(key, key).unwrap();
    }
    w.publish(&db.snapshot().unwrap()).await.unwrap();
    let mut reader = r.reader().await.unwrap();
    let (pages, len, _) = layout(&store).await;
    let good = read(&store, &pages).await;
    assert!(good.len() > 3 * len);
    // Valid pages in the wrong order must not pass either.
    let mut swapped = good.clone();
    swapped[..2 * len].rotate_left(len);
    // Damage a payload checksum, which the entry sum does not cover.
    let mut flipped = good.clone();
    flipped[len + 40] ^= 1;
    for bytes in [swapped, flipped] {
        store.put(&pages, bytes.into()).await.unwrap();
        assert!(matches!(r.reader().await, Err(Error::Invalid)));
    }
    store
        .put(&pages, good[..len].to_vec().into())
        .await
        .unwrap();
    assert!(r.reader().await.is_err());
    // The writer holds its own copy, and still refuses to collect garbage
    // once an object it refers to is gone.
    store.delete(&pages).await.unwrap();
    assert!(matches!(w.mark().await, Err(Error::Invalid)));
    // A successor has to load the manifest, so only a rewrite can repair it.
    let mut next = r.publisher(2).await.unwrap();
    let snap = db.snapshot().unwrap();
    assert!(next.publish(&snap).await.is_err());
    next.compact(&snap).await.unwrap();
    next.mark().await.unwrap();
    assert!(reader.refresh().await.unwrap());
    let fresh = r.reader().await.unwrap().snapshot();
    for view in [fresh, reader.snapshot()] {
        assert!(view.keys().eq(0..1000));
        assert!(view.contains(999, 999).await.unwrap());
    }
}
