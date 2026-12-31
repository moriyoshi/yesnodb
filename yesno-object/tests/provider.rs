//! A provider may return ETags and still ignore write preconditions.
use async_trait::async_trait;
use futures::stream::BoxStream;
use object_store::{
    memory::InMemory, path::Path, CopyOptions, GetOptions, GetResult, ListResult, MultipartUpload,
    ObjectMeta, ObjectStore, ObjectStoreExt, PutMode, PutMultipartOptions, PutOptions, PutPayload,
    PutResult, Result,
};
use std::{fmt, sync::Arc};
use yesno_object::{Error, Repository};

#[derive(Debug)]
struct Provider {
    inner: InMemory,
    ignore_create: bool,
    ignore_update: bool,
    lose_reply: bool,
    root_pause: std::sync::atomic::AtomicU8,
    fail_base: std::sync::atomic::AtomicBool,
    pause: Option<(tokio::sync::Notify, tokio::sync::Notify)>,
}
impl fmt::Display for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("fixture")
    }
}
#[async_trait]
impl ObjectStore for Provider {
    async fn put_opts(
        &self,
        p: &Path,
        data: PutPayload,
        mut opts: PutOptions,
    ) -> Result<PutResult> {
        if (self.ignore_create && matches!(opts.mode, PutMode::Create))
            || (self.ignore_update && matches!(opts.mode, PutMode::Update(_)))
        {
            opts.mode = PutMode::Overwrite
        }
        if p.as_ref().contains("/wal-base-v1/")
            && self
                .fail_base
                .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Err(object_store::Error::Generic {
                store: "fixture",
                source: "base unavailable".into(),
            });
        }
        let update = matches!(opts.mode, PutMode::Update(_));
        let stage = if update
            && p.as_ref().starts_with("wal/control-v1/")
            && p.filename().is_some_and(|s| s.len() == 64)
        {
            self.root_pause.swap(0, std::sync::atomic::Ordering::SeqCst)
        } else {
            0
        };
        if stage == 1 {
            self.pause.as_ref().unwrap().0.notify_one();
            std::future::pending::<()>().await;
        }
        let result = self.inner.put_opts(p, data, opts).await?;
        if stage == 2 {
            self.pause.as_ref().unwrap().0.notify_one();
            std::future::pending::<()>().await;
        }
        if update && p.filename() == Some("HEAD") {
            if let Some((entered, release)) = &self.pause {
                entered.notify_one();
                release.notified().await;
            }
        }
        if self.lose_reply
            && p.filename()
                .is_some_and(|s| s == "HEAD" || s.len() == 64 || uuid::Uuid::parse_str(s).is_ok())
        {
            return Err(object_store::Error::Generic {
                store: "fixture",
                source: "lost PUT response".into(),
            });
        }
        Ok(result)
    }
    async fn get_opts(&self, p: &Path, o: GetOptions) -> Result<GetResult> {
        self.inner.get_opts(p, o).await
    }
    async fn put_multipart_opts(
        &self,
        p: &Path,
        o: PutMultipartOptions,
    ) -> Result<Box<dyn MultipartUpload>> {
        self.inner.put_multipart_opts(p, o).await
    }
    fn delete_stream(
        &self,
        paths: BoxStream<'static, Result<Path>>,
    ) -> BoxStream<'static, Result<Path>> {
        self.inner.delete_stream(paths)
    }
    fn list(&self, p: Option<&Path>) -> BoxStream<'static, Result<ObjectMeta>> {
        self.inner.list(p)
    }
    async fn list_with_delimiter(&self, p: Option<&Path>) -> Result<ListResult> {
        self.inner.list_with_delimiter(p).await
    }
    async fn copy_opts(&self, a: &Path, b: &Path, o: CopyOptions) -> Result<()> {
        self.inner.copy_opts(a, b, o).await
    }
}

#[tokio::test]
async fn ignored_preconditions_cannot_claim_a_term() {
    for ignore_create in [true, false] {
        let store = Arc::new(Provider {
            inner: InMemory::new(),
            ignore_create,
            ignore_update: !ignore_create,
            lose_reply: false,
            root_pause: 0.into(),
            fail_base: false.into(),
            pause: None,
        });
        let repo = Repository::new(store.clone(), Path::from("db"), "a".into());
        assert!(matches!(
            repo.publisher(1).await,
            Err(Error::UnsafeProvider)
        ));
        assert!(matches!(
            store.head(&Path::from("db/HEAD")).await,
            Err(object_store::Error::NotFound { .. })
        ));
        #[cfg(feature = "wal")]
        {
            use yesno_blob::{Kv, ObjectKv};
            let kv = ObjectKv::new(store.clone(), Path::from("kv"));
            assert!(kv.compare_exchange("key", None, vec![1]).await.is_err());
            assert_eq!(kv.get("key").await.unwrap(), None);
        }
    }
}
#[tokio::test]
async fn readback_resolves_lost_responses_and_stray_probes_do_not_block_creation() {
    let store = Arc::new(Provider {
        inner: InMemory::new(),
        ignore_create: false,
        ignore_update: false,
        lose_reply: true,
        root_pause: 0.into(),
        fail_base: false.into(),
        pause: None,
    });
    let repo = Repository::new(store.clone(), Path::from("db"), "a".into());
    store
        .put(
            &Path::from(format!("db/probe-{}", uuid::Uuid::new_v4())),
            "x".into(),
        )
        .await
        .unwrap();
    let mut w = repo.publisher(1).await.unwrap();
    w.publish(&yesno_core::Db::new().snapshot().unwrap())
        .await
        .unwrap();
    assert_eq!(repo.reader().await.unwrap().snapshot().generation(), 1);
    #[cfg(feature = "wal")]
    {
        use yesno_blob::{Kv, ObjectKv};
        let kv = ObjectKv::new(store, Path::from("kv"));
        assert!(kv.compare_exchange("key", None, vec![1]).await.unwrap());
        assert!(kv
            .compare_exchange("key", Some(vec![1]), vec![2])
            .await
            .unwrap());
        assert_eq!(kv.get("key").await.unwrap(), Some(vec![2]));
    }
}

#[cfg(feature = "wal")]
#[tokio::test]
async fn rejected_kv_cannot_fence_the_live_publisher() {
    use futures::TryStreamExt;
    use yesno_blob::ObjectKv;
    use yesno_object::wal::Change;
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::new(Arc::new(InMemory::new()), Path::from("data"), "db".into());
    let prefix = Path::from("kv");
    let good = Arc::new(InMemory::new());
    let kv = ObjectKv::new(good.clone(), prefix.clone());
    let mut w = repo
        .create_writer(1, 1, Arc::new(kv), dir.path())
        .await
        .unwrap();
    let broken = Arc::new(Provider {
        inner: InMemory::new(),
        ignore_create: false,
        ignore_update: true,
        lose_reply: false,
        root_pause: 0.into(),
        fail_base: false.into(),
        pause: None,
    });
    // Give takeover a valid root so a missing root cannot mask a late probe.
    let mut objects = good.list(Some(&prefix));
    while let Some(meta) = objects.try_next().await.unwrap() {
        let bytes = good
            .get(&meta.location)
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        broken.put(&meta.location, bytes.into()).await.unwrap();
    }
    let bad = ObjectKv::new(broken, prefix);
    assert!(matches!(
        repo.recover_writer(2, Arc::new(bad), dir.path()).await,
        Err(Error::Io(error)) if error.to_string() == "KV service ignored conditional write"
    ));
    assert_eq!(repo.term().await.unwrap(), 1);
    w.commit(&[Change::Insert(1, 42)]).await.unwrap();
    w.publish().await.unwrap();
    assert!(repo
        .reader()
        .await
        .unwrap()
        .snapshot()
        .contains(1, 42)
        .await
        .unwrap());
}

#[cfg(feature = "wal")]
#[tokio::test(start_paused = true)]
async fn cancelled_publication_cannot_stall_commits_or_lose_head() {
    use yesno_object::wal::Change::Insert;
    let store = Arc::new(Provider {
        inner: InMemory::new(),
        ignore_create: false,
        ignore_update: false,
        lose_reply: false,
        root_pause: 0.into(),
        fail_base: false.into(),
        pause: Some(Default::default()),
    });
    let (entered, release) = store.pause.as_ref().unwrap();
    let repo = Repository::new(store.clone(), Path::from("db"), "id".into());
    let dir = tempfile::tempdir().unwrap();
    let g = repo
        .create_object_writer(1, 2, dir.path())
        .await
        .unwrap()
        .grouped(Default::default())
        .unwrap();
    g.commit(vec![Insert(1, 1)]).await.unwrap();
    {
        let mut p = std::pin::pin!(g.publish());
        tokio::select! {_=&mut p=>panic!("published too early"),_=entered.notified()=>{}}
    }
    let mut p = std::pin::pin!(g.publish());
    assert!(futures::poll!(&mut p).is_pending());
    assert_eq!(
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            g.commit(vec![Insert(1, 2)])
        )
        .await
        .unwrap()
        .unwrap(),
        2
    );
    release.notify_one();
    tokio::select! {_=&mut p=>panic!("second publication failed or finished early"),_=entered.notified()=>{}}
    release.notify_one();
    assert_eq!(p.await.unwrap().version, 2);
    drop(g.shutdown().await.unwrap());
    assert_eq!(repo.reader().await.unwrap().snapshot().cardinality(1), 2);
}

#[cfg(feature = "wal")]
#[tokio::test]
async fn direct_lost_replies_and_automatic_checkpoint() {
    use futures::TryStreamExt;
    use yesno_object::wal::Change::Insert;
    let store = Arc::new(Provider {
        inner: InMemory::new(),
        ignore_create: false,
        ignore_update: false,
        lose_reply: true,
        root_pause: 0.into(),
        fail_base: false.into(),
        pause: None,
    });
    let work = tempfile::tempdir().unwrap();
    for path in ["", "wal", "wal/control-v1"] {
        let bad = Repository::new(store.clone(), Path::from(path), "same".into());
        assert!(matches!(
            bad.create_object_writer(1, 1, work.path()).await,
            Err(Error::Invalid)
        ));
    }
    assert!(store.list(None).try_next().await.unwrap().is_none());
    let repo = Repository::new(store.clone(), Path::from("db"), "same".into());
    let mut db = repo.create_object_writer(1, 1, work.path()).await.unwrap();
    db.set_object_checkpoint_target(1.try_into().unwrap());
    db.commit(&[Insert(1, 1)]).await.unwrap();
    store
        .fail_base
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(db.commit(&[Insert(1, 99)]).await.is_err());
    assert!(!db.snapshot().unwrap().contains(1, 99).unwrap());
    db.commit(&[Insert(1, 2)]).await.unwrap();
    assert!(store
        .list(Some(&Path::from("db/wal-base-v1")))
        .try_next()
        .await
        .unwrap()
        .is_some());
    drop(db);
    let mut next = repo.recover_object_writer(2, work.path()).await.unwrap();
    next.commit(&[Insert(1, 3)]).await.unwrap();
    drop(next);
    let again = repo.recover_object_writer(3, work.path()).await.unwrap();
    assert_eq!(again.snapshot().unwrap().cardinality(1).unwrap(), 3);
}

#[cfg(feature = "wal")]
#[tokio::test]
async fn direct_takeover_on_either_side_of_the_root() {
    use yesno_object::wal::Change::Insert;
    for side in [1, 2] {
        let store = Arc::new(Provider {
            inner: InMemory::new(),
            ignore_create: false,
            ignore_update: false,
            lose_reply: false,
            root_pause: 0.into(),
            fail_base: false.into(),
            pause: Some(Default::default()),
        });
        let (entered, release) = store.pause.as_ref().unwrap();
        let repo = Repository::new(store.clone(), Path::from("data"), "id".into());
        let work = tempfile::tempdir().unwrap();
        let mut w = repo.create_object_writer(1, 4, work.path()).await.unwrap();
        let batch = |v| (0..64).map(|k| Insert(k, v)).collect::<Vec<_>>();
        w.commit(&batch(1)).await.unwrap();
        store
            .root_pause
            .store(side, std::sync::atomic::Ordering::SeqCst);
        let second = batch(2);
        tokio::select! {
            _=w.commit(&second)=>panic!("acknowledged while paused"),
            _=entered.notified()=>{}
        }
        assert!(w.snapshot().is_err());
        release.notify_one();
        let next = repo.recover_object_writer(2, work.path()).await.unwrap();
        let s = next.snapshot().unwrap();
        for k in 0..64 {
            assert!(s.contains(k, 1).unwrap());
            assert_eq!(s.contains(k, 2).unwrap(), side == 2);
        }
    }
}
