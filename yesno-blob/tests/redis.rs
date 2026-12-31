#![cfg(feature = "redis")]
use yesno_blob::{Condition::*, Kv, Mutation::*, RedisKv, Transaction, TransactionOutcome::*};

#[tokio::test]
#[ignore = "requires a disposable Redis primary with AOF always"]
async fn redis_binary_transactions() {
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    let ns = uuid::Uuid::new_v4().to_string();
    let a = connect(&url, &ns).await.unwrap();
    let b = connect(&url, &ns).await.unwrap();
    assert!(a.capabilities().transactions);
    assert_eq!(a.len("empty").await.unwrap(), None);
    assert!(a.compare_exchange("empty", None, vec![]).await.unwrap());
    assert!(!a.compare_exchange("empty", None, vec![1]).await.unwrap());
    assert_eq!(a.len("empty").await.unwrap(), Some(0));
    let first = || Transaction {
        conditions: vec![Missing("a".into()), LengthEquals("empty".into(), 0)],
        mutations: vec![
            Append("a".into(), vec![0, 255]),
            Put("b".into(), vec![6]),
            Delete("empty".into()),
        ],
    };
    let (x, y) = tokio::join!(a.transact(first()), b.transact(first()));
    let receipt = match (x.unwrap(), y.unwrap()) {
        (Applied(r), Conflict) | (Conflict, Applied(r)) => r,
        _ => panic!("expected one winner"),
    };
    a.sync(receipt).await.unwrap();
    let update = |length| Transaction {
        conditions: vec![
            Exists("a".into()),
            LengthEquals("a".into(), length),
            ValueEquals("b".into(), vec![6]),
        ],
        mutations: vec![Append("a".into(), vec![7, 0]), Delete("b".into())],
    };
    assert!(matches!(
        a.transact(update(u64::MAX)).await.unwrap(),
        Conflict
    ));
    assert_eq!(
        a.get_many(&["a".into(), "b".into(), "empty".into()])
            .await
            .unwrap(),
        vec![Some(vec![0, 255]), Some(vec![6]), None]
    );
    let Applied(receipt) = a.transact(update(2)).await.unwrap() else {
        panic!()
    };
    a.sync(receipt).await.unwrap();
    assert_eq!(
        b.get_range("a", 1..u64::MAX).await.unwrap(),
        Some(vec![255, 7, 0])
    );
    assert_eq!(b.get_range("a", 0..0).await.unwrap(), Some(vec![]));
    assert_eq!(b.get_range("b", 0..1).await.unwrap(), None);
    let bad = Transaction {
        conditions: vec![],
        mutations: vec![Delete("a".into()), Append("a".into(), vec![])],
    };
    assert!(matches!(a.transact(bad).await,Err(e) if e.kind()==std::io::ErrorKind::InvalidInput));
    assert_eq!(b.len("a").await.unwrap(), Some(4));
}

#[tokio::test]
#[ignore = "requires the disposable gate server with appendfsync everysec"]
async fn redis_refuses_unsafe_policy() {
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    assert!(matches!(connect(&url,"refuse").await,Err(e) if e.to_string().contains("AOF always")));
}

async fn connect(url: &str, namespace: &str) -> std::io::Result<RedisKv> {
    if std::env::var("YESNO_REDIS_MODE").as_deref() == Ok("lua") {
        RedisKv::connect_with_lua(url, namespace).await
    } else {
        RedisKv::connect(url, namespace).await
    }
}

#[tokio::test]
#[ignore = "requires the disposable Redis gate"]
async fn redis_rejects_wrong_type_before_writes() {
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    let ns = uuid::Uuid::new_v4().to_string();
    let kv = connect(&url, &ns).await.unwrap();
    let mut conn = redis::Client::open(url.as_str())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let tail = format!("yesno:{}:{ns}:tail", ns.len());
    redis::cmd("LPUSH")
        .arg(tail)
        .arg("bad")
        .query_async::<()>(&mut conn)
        .await
        .unwrap();
    let tx = Transaction {
        conditions: vec![],
        mutations: vec![Put("root".into(), vec![1]), Append("tail".into(), vec![0])],
    };
    assert!(kv.transact(tx).await.is_err());
    let fresh = connect(&url, &ns).await.unwrap();
    assert_eq!(fresh.get("root").await.unwrap(), None);
    assert!(fresh.get_many(&["tail".into()]).await.is_err());
}

// Poll the transaction once on a single-thread runtime, then let the Redis
// driver send the probes without polling the transaction a second time.
// CLIENT LIST confirms MULTI was accepted before the competing operation.
async fn await_multi(conn: &mut redis::aio::MultiplexedConnection) {
    for _ in 0..100 {
        let clients: String = redis::cmd("CLIENT")
            .arg("LIST")
            .query_async(conn)
            .await
            .unwrap();
        if clients
            .lines()
            .any(|l| l.split_whitespace().any(|s| s == "multi=0"))
        {
            return;
        }
    }
    panic!("no open transaction");
}

#[tokio::test]
#[ignore = "requires native Redis gate with scripting disabled"]
async fn redis_native_watch_and_cancellation() {
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    let ns = uuid::Uuid::new_v4().to_string();
    assert!(RedisKv::connect_with_lua(&url, &ns).await.is_err());
    let kv = RedisKv::connect(&url, &ns).await.unwrap();
    let other = RedisKv::connect(&url, &ns).await.unwrap();
    let mut observer = redis::Client::open(url.as_str())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    for key in ["root", "tail"] {
        let root = format!("root-{key}");
        let tail = format!("tail-{key}");
        let mut pending = std::pin::pin!(kv.transact(Transaction {
            conditions: vec![Missing(root.clone())],
            mutations: vec![Append(tail.clone(), vec![1]), Put(root.clone(), vec![2])],
        }));
        assert!(futures::poll!(&mut pending).is_pending());
        await_multi(&mut observer).await;
        let target = if key == "root" { &root } else { &tail };
        assert!(other.compare_exchange(target, None, vec![3]).await.unwrap());
        assert!(matches!(pending.await.unwrap(), Conflict));
        let untouched = if key == "root" { &tail } else { &root };
        assert_eq!(kv.get(untouched).await.unwrap(), None);
        assert_eq!(kv.get(target).await.unwrap(), Some(vec![3]));
    }
    let mut reader = std::pin::pin!(kv.get("cancelled"));
    {
        let mut write = std::pin::pin!(kv.compare_exchange("cancelled", None, vec![9]));
        assert!(futures::poll!(&mut write).is_pending());
        await_multi(&mut observer).await;
        assert!(futures::poll!(&mut reader).is_pending());
    }
    assert!(reader.await.is_err());
    assert_eq!(other.get("cancelled").await.unwrap(), None);
}

#[tokio::test]
#[ignore = "requires Redis gate to deny MULTI"]
async fn redis_native_requires_multi() {
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    assert!(
        matches!(RedisKv::connect(&url,"multi").await,Err(e) if e.to_string().to_ascii_lowercase().contains("multi"))
    );
}
