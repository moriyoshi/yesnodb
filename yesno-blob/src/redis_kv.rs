//! Standalone Redis or single-Region Amazon MemoryDB. A fixed connection is part of the durability
//! contract. Never reconnect or fail over transparently after a lost reply.
use crate::{
    Capabilities, CommitReceipt, Condition, Kv, Mutation, Transaction, TransactionOutcome,
};
use async_trait::async_trait;
use futures::{stream::FuturesUnordered, FutureExt, StreamExt};
use redis::{
    aio::MultiplexedConnection, cmd, AsyncConnectionConfig, Client, ConnectionAddr, ConnectionInfo,
    IntoConnectionInfo, Pipeline, Value,
};
use std::{
    collections::{HashMap, HashSet},
    io,
    ops::Range,
    time::Duration,
};
use tokio::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    NativeAof,
    LuaAof,
    MemoryDb,
}

/// Redis binary strings in an exclusive namespace on a dedicated primary.
/// Standalone Redis requires AOF always, fsync during rewrites, no eviction, no TTLs and no
/// automatic failover. Provision Redis separately and keep its policy fixed.
/// For Amazon MemoryDB see [Self::connect_memorydb]. A cancelled or failed transaction or atomic read
/// discards the socket, so reconnect and recover before continuing.
pub struct RedisKv {
    conn: Mutex<Option<MultiplexedConnection>>,
    mode: Mode,
    prefix: String,
}

impl RedisKv {
    /// Connect using native Redis commands. Supply a redis:// or redis+unix://
    /// URL over a trusted transport. No scripting permissions are needed.
    pub async fn connect(url: &str, namespace: &str) -> io::Result<Self> {
        Self::open(url, namespace, Mode::NativeAof).await
    }

    /// Opt into a single-round-trip EVAL write path. Requires scripting
    /// permission. Both modes use the same keys, format and durability policy.
    pub async fn connect_with_lua(url: &str, namespace: &str) -> io::Result<Self> {
        Self::open(url, namespace, Mode::LuaAof).await
    }

    /// Connect to an Amazon MemoryDB 7+ single-Region cluster using a
    /// rediss:// cluster endpoint, database zero and a noeviction policy.
    /// The caller must ensure the cluster is **not** a Multi-Region member.
    /// This trusts AWS durable write acknowledgments. All keys in a namespace
    /// share one slot. After failover reopen and recover with a higher term.
    pub async fn connect_memorydb(url: &str, namespace: &str) -> io::Result<Self> {
        Self::open(url, namespace, Mode::MemoryDb).await
    }

    async fn open(url: &str, namespace: &str, mode: Mode) -> io::Result<Self> {
        if namespace.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let info = url.into_connection_info().map_err(io::Error::other)?;
        if mode == Mode::MemoryDb {
            validate_endpoint(&info)?;
            return Self::locate(info, memorydb_prefix(namespace), validate_endpoint).await;
        }
        let prefix = format!("yesno:{}:{namespace}:", namespace.len());
        Self::checked(connect_node(info, RESPONSE).await?, mode, prefix).await
    }

    /// Find a primary that accepts a durable write. The cluster endpoint leads
    /// to any node, and after a failover the old primary can still answer and
    /// name itself, or be named by others while it is unreachable. Probe every
    /// named primary and ask every other node at the same time, so that no
    /// dead node delays the rest. Only a probe decides. It has to write to the
    /// shared log, which a deposed primary cannot, so at most one succeeds.
    async fn locate(
        seed: ConnectionInfo,
        prefix: String,
        allowed: fn(&ConnectionInfo) -> io::Result<()>,
    ) -> io::Result<Self> {
        let at = |(host, port): (String, u16)| {
            let mut info = seed.clone();
            info.addr = match seed.addr {
                ConnectionAddr::TcpTls { .. } => ConnectionAddr::TcpTls {
                    host,
                    port,
                    insecure: false,
                    tls_params: None,
                },
                _ => ConnectionAddr::Tcp(host, port),
            };
            allowed(&info).map(|()| info)
        };
        enum Step {
            /// The nodes known at an address, with the claimed primary first.
            View(String, io::Result<Vec<(String, u16)>>),
            Probe(io::Result<RedisKv>, String),
        }
        let prefix = &prefix;
        let ask = |info: ConnectionInfo| {
            async move {
                let from = info.addr.to_string();
                let view = async {
                    let mut conn = connect_node(info, PROBE).await?;
                    discover(&mut conn, prefix).await
                };
                Step::View(from, view.await)
            }
            .boxed()
        };
        let probe = |info: ConnectionInfo, what: String| {
            async move {
                let kv = async {
                    let conn = connect_node(info, PROBE).await?;
                    Self::checked(conn, Mode::MemoryDb, prefix.clone()).await
                };
                Step::Probe(kv.await, what)
            }
            .boxed()
        };
        let mut steps = FuturesUnordered::from_iter([ask(seed.clone())]);
        let (mut asked, mut probed) = (HashSet::new(), HashSet::new());
        let mut failures = vec![];
        while let Some(step) = steps.next().await {
            let (from, nodes) = match step {
                Step::Probe(Ok(kv), _) => return Ok(kv),
                Step::Probe(Err(e), what) => {
                    failures.push(format!("{what}: {e}"));
                    continue;
                }
                Step::View(from, Err(e)) => {
                    failures.push(format!("discovery at {from}: {e}"));
                    continue;
                }
                Step::View(from, Ok(nodes)) => (from, nodes),
            };
            for (i, node) in nodes.into_iter().enumerate() {
                let (seen, what) = if i == 0 {
                    let what = format!("primary {}:{} named by {from}", node.0, node.1);
                    (&mut probed, what)
                } else {
                    let what = format!("node {}:{} named by {from}", node.0, node.1);
                    (&mut asked, what)
                };
                if seen.len() == MAX_NODES || !seen.insert(node.clone()) {
                    continue;
                }
                match at(node) {
                    Ok(info) if i == 0 => steps.push(probe(info, what)),
                    Ok(info) => steps.push(ask(info)),
                    Err(e) => failures.push(format!("{what}: {e}")),
                }
            }
        }
        Err(io::Error::other(format!(
            "no usable MemoryDB primary: {}",
            failures.join("; ")
        )))
    }

    async fn checked(conn: MultiplexedConnection, mode: Mode, prefix: String) -> io::Result<Self> {
        let kv = Self {
            conn: Mutex::new(Some(conn)),
            mode,
            prefix,
        };
        kv.check().await?;
        if let Some(conn) = &mut *kv.conn.lock().await {
            conn.set_response_timeout(RESPONSE);
        }
        Ok(kv)
    }

    // Taking the only socket out of the slot while it carries WATCH/MULTI
    // state makes cancellation fail closed. No other caller can submit a
    // command until the socket is known to be back in normal mode.
    fn closed() -> io::Error {
        io::Error::other("Redis operation interrupted, reopen and recover")
    }

    async fn read<T: redis::FromRedisValue>(&self, pipe: &mut Pipeline) -> io::Result<T> {
        let mut slot = self.conn.lock().await;
        let mut conn = slot.take().ok_or_else(Self::closed)?;
        let result = pipe
            .atomic()
            .query_async(&mut conn)
            .await
            .map_err(io::Error::other)?;
        *slot = Some(conn);
        Ok(result)
    }

    fn key(&self, key: &str) -> String {
        format!("{}{key}", self.prefix)
    }
}

/// Limit for each reply in normal operation. A timeout there ends the writer.
const RESPONSE: Duration = Duration::from_secs(10);
/// Limit for each reply while looking for a primary. Giving up on a node that
/// is failing over costs nothing, and waiting on it delays finding another.
const PROBE: Duration = Duration::from_secs(3);
/// Bound discovery against a server that keeps naming new nodes.
const MAX_NODES: usize = 16;

async fn connect_node(
    info: ConnectionInfo,
    response: Duration,
) -> io::Result<MultiplexedConnection> {
    // Feature unification can enable both rustls providers. Preserve any
    // application choice and supply the same default as yesno-server.
    if matches!(info.addr, ConnectionAddr::TcpTls { .. })
        && rustls::crypto::CryptoProvider::get_default().is_none()
    {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let config = AsyncConnectionConfig::new()
        .set_connection_timeout(Duration::from_secs(5))
        .set_response_timeout(response);
    Client::open(info)
        .map_err(io::Error::other)?
        .get_multiplexed_async_connection_with_config(&config)
        .await
        .map_err(io::Error::other)
}

// Never send credentials to a plaintext or unrelated discovery target.
fn validate_endpoint(info: &ConnectionInfo) -> io::Result<()> {
    if let ConnectionAddr::TcpTls {
        host,
        insecure: false,
        ..
    } = &info.addr
    {
        let domain = host
            .strip_suffix(".amazonaws.com")
            .or_else(|| host.strip_suffix(".amazonaws.com.cn"));
        if info.redis.db == 0
            && domain
                .and_then(|d| d.rsplit_once(".memorydb."))
                .is_some_and(|(name, region)| {
                    !name.is_empty() && !region.is_empty() && !region.contains('.')
                })
        {
            return Ok(());
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "MemoryDB requires a verified AWS MemoryDB rediss endpoint and database zero",
    ))
}

fn memorydb_prefix(namespace: &str) -> String {
    use sha2::{Digest, Sha256};
    // Never let braces in a namespace or user key choose the hash tag.
    format!(
        "yesno:memorydb:{{{:x}}}:",
        Sha256::digest(namespace.as_bytes())
    )
}

// Discover only at open. A stale route must fail the probe or a subsequent
// operation. Never transparently replay a possibly acknowledged transaction.
async fn discover(
    seed: &mut MultiplexedConnection,
    prefix: &str,
) -> io::Result<Vec<(String, u16)>> {
    let (slot, ranges): (u16, Vec<Value>) = redis::pipe()
        .cmd("CLUSTER")
        .arg("KEYSLOT")
        .arg(prefix)
        .cmd("CLUSTER")
        .arg("SLOTS")
        .query_async(seed)
        .await
        .map_err(io::Error::other)?;
    nodes_for(slot, &ranges)
}

/// Nodes that serve a slot, with the claimed primary first.
fn nodes_for(slot: u16, ranges: &[Value]) -> io::Result<Vec<(String, u16)>> {
    fn text(value: &Value) -> Option<&str> {
        match value {
            Value::BulkString(v) => std::str::from_utf8(v).ok(),
            Value::SimpleString(s) => Some(s),
            _ => None,
        }
    }
    fn node(value: &Value) -> Option<(String, u16)> {
        let Value::Array(node) = value else {
            return None;
        };
        let [address, Value::Int(port), ..] = node.as_slice() else {
            return None;
        };
        let port = u16::try_from(*port).ok()?;
        // Redis 7 can advertise an IP first and a DNS name in metadata.
        if let Some(Value::Array(metadata)) = node.get(3) {
            for pair in metadata.as_chunks::<2>().0 {
                if text(&pair[0]) == Some("hostname") {
                    if let Some(host) = text(&pair[1]).filter(|s| !s.is_empty()) {
                        return Some((host.to_owned(), port));
                    }
                }
            }
        }
        Some((text(address)?.to_owned(), port))
    }
    for range in ranges {
        let Value::Array(fields) = range else {
            continue;
        };
        let [Value::Int(start), Value::Int(end), primary, replicas @ ..] = fields.as_slice() else {
            continue;
        };
        if !(*start..=*end).contains(&i64::from(slot)) {
            continue;
        }
        // Never promote a replica because the primary was unreadable.
        let Some(primary) = node(primary) else {
            break;
        };
        return Ok(std::iter::once(primary)
            .chain(replicas.iter().filter_map(node))
            .collect());
    }
    Err(io::Error::other("no MemoryDB primary for namespace slot"))
}

// Each operation has one key and a pair (opcode, binary operand). Preflight
// types, ACLs and sizes before mutation because Redis script errors do not
// roll back earlier commands. One mutation per key makes size checks exact.
// All offsets in root values remain opaque binary strings.
const APPLY: &str = r#"
local count=tonumber(ARGV[1])
for i,key in ipairs(KEYS) do
  local op=ARGV[2*i]
  local arg=ARGV[2*i+1]
  if op=='missing' then
    if redis.call('EXISTS',key)~=0 then return 0 end
  elseif op=='exists' then
    if redis.call('EXISTS',key)==0 then return 0 end
  elseif op=='value' then
    if redis.call('GET',key)~=arg then return 0 end
  elseif op=='length' then
    if redis.call('EXISTS',key)==0 or tostring(redis.call('STRLEN',key))~=arg then return 0 end
  elseif op=='DEL' then
    if not redis.acl_check_cmd(op,key) then return redis.error_reply('DEL forbidden') end
  else
    if not redis.acl_check_cmd(op,key,arg) then return redis.error_reply('write forbidden') end
    local n=string.len(arg)
    if op=='APPEND' then n=n+redis.call('STRLEN',key) end
    if n>536870912 then return redis.error_reply('string too large') end
  end
end
for i=count+1,#KEYS do
  local op=ARGV[2*i]
  if op=='DEL' then redis.call(op,KEYS[i])
  else redis.call(op,KEYS[i],ARGV[2*i+1]) end
end
return 1
"#;

#[async_trait]
impl Kv for RedisKv {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            transactions: true,
            atomic_reads: true,
            native_ranges: true,
        }
    }
    async fn check(&self) -> io::Result<()> {
        let settings = [
            ("appendonly", "yes"),
            ("appendfsync", "always"),
            ("no-appendfsync-on-rewrite", "no"),
            ("maxmemory-policy", "noeviction"),
            ("cluster-enabled", "no"),
        ];
        let mut slot = self.conn.lock().await;
        let conn = slot.as_mut().ok_or_else(Self::closed)?;
        if self.mode == Mode::MemoryDb {
            let memory: String = cmd("INFO")
                .arg("memory")
                .query_async(conn)
                .await
                .map_err(io::Error::other)?;
            if !memory.lines().any(|l| l == "maxmemory_policy:noeviction") {
                return Err(io::Error::other("MemoryDB requires noeviction"));
            }
        } else {
            let values: HashMap<String, String> = cmd("CONFIG")
                .arg("GET")
                .arg(settings.map(|(k, _)| k).as_slice())
                .arg("proto-max-bulk-len")
                .query_async(conn)
                .await
                .map_err(io::Error::other)?;
            if settings
                .iter()
                .any(|(k, v)| values.get(*k).map(String::as_str) != Some(*v))
                || !values
                    .get("proto-max-bulk-len")
                    .and_then(|s| s.parse::<u64>().ok())
                    .is_some_and(|v| v >= 512 << 20)
            {
                return Err(io::Error::other("Redis requires standalone AOF always, rewrite fsync, noeviction and standard string capacity"));
            }
        }
        let info: String = cmd("INFO")
            .arg("replication")
            .query_async(conn)
            .await
            .map_err(io::Error::other)?;
        if !info.lines().any(|l| l == "role:master") {
            return Err(io::Error::other("Redis is not primary"));
        }
        drop(slot);
        // The WAL capability check deliberately conflicts. Exercise the
        // success path too, before fencing the previous writer. Deleting a
        // watched, absent key leaves no probe values behind.
        let key = format!("probe/{}", uuid::Uuid::new_v4());
        let condition = if self.mode == Mode::MemoryDb {
            // Exercise a real write and its acknowledgment before takeover.
            if !self.compare_exchange(&key, None, vec![1]).await? {
                return Err(io::Error::other("MemoryDB probe conflicted"));
            }
            Condition::ValueEquals(key.clone(), vec![1])
        } else {
            Condition::Missing(key.clone())
        };
        match self
            .transact(Transaction {
                conditions: vec![condition],
                mutations: vec![Mutation::Delete(key)],
            })
            .await?
        {
            TransactionOutcome::Applied(receipt) => self.sync(receipt).await,
            TransactionOutcome::Conflict => Err(io::Error::other("Redis probe conflicted")),
        }
    }
    async fn get(&self, key: &str) -> io::Result<Option<Vec<u8>>> {
        let mut slot = self.conn.lock().await;
        cmd("GET")
            .arg(self.key(key))
            .query_async(slot.as_mut().ok_or_else(Self::closed)?)
            .await
            .map_err(io::Error::other)
    }
    async fn get_many(&self, keys: &[String]) -> io::Result<Vec<Option<Vec<u8>>>> {
        if keys.is_empty() {
            return Ok(vec![]);
        }
        // MGET silently treats a non-string as missing. Keep GET type errors.
        let mut pipe = redis::pipe();
        for k in keys {
            pipe.cmd("GET").arg(self.key(k));
        }
        self.read(&mut pipe).await
    }
    async fn len(&self, key: &str) -> io::Result<Option<u64>> {
        let key = self.key(key);
        let (exists, n): (bool, u64) = self
            .read(
                redis::pipe()
                    .cmd("EXISTS")
                    .arg(&key)
                    .cmd("STRLEN")
                    .arg(&key),
            )
            .await?;
        Ok(exists.then_some(n))
    }
    async fn get_range(&self, key: &str, r: Range<u64>) -> io::Result<Option<Vec<u8>>> {
        if r.start > r.end {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if r.is_empty() || r.start >= LIMIT {
            return Ok(self.len(key).await?.map(|_| vec![]));
        }
        let key = self.key(key);
        let (exists, value): (bool, Vec<u8>) = self
            .read(
                redis::pipe()
                    .cmd("EXISTS")
                    .arg(&key)
                    .cmd("GETRANGE")
                    .arg(&key)
                    .arg(r.start)
                    .arg(r.end.min(LIMIT) - 1),
            )
            .await?;
        Ok(exists.then_some(value))
    }
    async fn transact(&self, tx: Transaction) -> io::Result<TransactionOutcome> {
        tx.validate()?;
        let mut slot = self.conn.lock().await;
        let mut conn = slot.take().ok_or_else(Self::closed)?;
        let result = if self.mode != Mode::NativeAof {
            self.lua_transaction(&mut conn, tx).await
        } else {
            self.native_transaction(&mut conn, tx).await
        };
        if result.is_ok() {
            *slot = Some(conn);
        }
        result
    }
    async fn compare_exchange(
        &self,
        key: &str,
        old: Option<Vec<u8>>,
        next: Vec<u8>,
    ) -> io::Result<bool> {
        let condition = match old {
            None => Condition::Missing(key.into()),
            Some(v) => Condition::ValueEquals(key.into(), v),
        };
        match self
            .transact(Transaction {
                conditions: vec![condition],
                mutations: vec![Mutation::Put(key.into(), next)],
            })
            .await?
        {
            TransactionOutcome::Conflict => Ok(false),
            TransactionOutcome::Applied(receipt) => {
                self.sync(receipt).await?;
                Ok(true)
            }
        }
    }
}

// The configured Redis string limit is checked at connection time. Stay
// within the standard 512 MiB even if the server permits larger strings.
const LIMIT: u64 = 512 << 20;

fn check_append(existing: i64, added: usize) -> io::Result<()> {
    if existing < 0 || added as u64 > LIMIT || existing as u64 > LIMIT - added as u64 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(())
}

impl RedisKv {
    async fn lua_transaction(
        &self,
        conn: &mut MultiplexedConnection,
        tx: Transaction,
    ) -> io::Result<TransactionOutcome> {
        let n = tx.conditions.len();
        let mut keys = Vec::new();
        let mut args = Vec::new();
        for condition in tx.conditions {
            let (key, op, value) = match condition {
                Condition::Missing(k) => (k, "missing", vec![]),
                Condition::Exists(k) => (k, "exists", vec![]),
                Condition::ValueEquals(k, v) => (k, "value", v),
                Condition::LengthEquals(k, v) => (k, "length", v.to_string().into_bytes()),
            };
            keys.push(self.key(&key));
            args.push((op, value));
        }
        for mutation in tx.mutations {
            let (key, op, value) = match mutation {
                Mutation::Append(k, v) => (k, "APPEND", v),
                Mutation::Put(k, v) => (k, "SET", v),
                Mutation::Delete(k) => (k, "DEL", vec![]),
            };
            keys.push(self.key(&key));

            args.push((op, value));
        }
        let mut pipeline = redis::pipe();
        pipeline
            .cmd("EVAL")
            .arg(APPLY)
            .arg(keys.len())
            .arg(&keys)
            .arg(n);
        for (op, v) in args {
            pipeline.arg(op).arg(v);
        }
        if self.mode == Mode::MemoryDb {
            // A successful single-Region MemoryDB write already includes
            // persistence to the Multi-AZ transaction log.
            let (reply,): (Value,) = pipeline.query_async(conn).await.map_err(io::Error::other)?;
            return match reply {
                Value::Int(0) => Ok(TransactionOutcome::Conflict),
                Value::Int(1) => Ok(TransactionOutcome::Applied(CommitReceipt::durable())),
                _ => Err(io::Error::other("unexpected MemoryDB EVAL reply")),
            };
        }
        // No MULTI here. WAITAOF must run outside the script on the exact
        // same socket. Pipeline both commands even if the caller cancels.
        let (applied, (local, _)): (i64, (u64, u64)) = pipeline
            .cmd("WAITAOF")
            .arg(1)
            .arg(0)
            .arg(5000)
            .query_async(conn)
            .await
            .map_err(io::Error::other)?;
        match (applied, local) {
            (0, _) => Ok(TransactionOutcome::Conflict),
            (1, 1) => Ok(TransactionOutcome::Applied(CommitReceipt::durable())),
            _ => Err(io::Error::other("Redis AOF durability unconfirmed")),
        }
    }
}

impl RedisKv {
    async fn native_transaction(
        &self,
        conn: &mut MultiplexedConnection,
        tx: Transaction,
    ) -> io::Result<TransactionOutcome> {
        let mut keys = std::collections::BTreeSet::new();
        for condition in &tx.conditions {
            let (Condition::Exists(k)
            | Condition::Missing(k)
            | Condition::ValueEquals(k, _)
            | Condition::LengthEquals(k, _)) = condition;
            keys.insert(self.key(k));
        }
        for mutation in &tx.mutations {
            let (Mutation::Append(k, _) | Mutation::Put(k, _) | Mutation::Delete(k)) = mutation;
            keys.insert(self.key(k));
        }
        // WATCH every predicate and every write, including blind appends.
        // Wait for MULTI to succeed before sending writes. Otherwise an ACL
        // denial of MULTI could leave all subsequent writes unconditional.
        let mut probe = redis::pipe();
        probe.cmd("WATCH").arg(keys.into_iter().collect::<Vec<_>>());
        for condition in &tx.conditions {
            match condition {
                Condition::Missing(k) | Condition::Exists(k) => {
                    probe.cmd("EXISTS").arg(self.key(k));
                }
                Condition::ValueEquals(k, _) => {
                    probe.cmd("GET").arg(self.key(k));
                }
                Condition::LengthEquals(k, _) => {
                    let key = self.key(k);
                    probe.cmd("EXISTS").arg(&key).cmd("STRLEN").arg(&key);
                }
            }
        }
        // STRLEN also rejects a non-string before EXEC. Redis would otherwise
        // run later commands, including the root SET, after a failed APPEND.
        for mutation in &tx.mutations {
            if let Mutation::Append(k, _) = mutation {
                probe.cmd("STRLEN").arg(self.key(k));
            }
        }
        let values: Vec<Value> = probe
            .cmd("MULTI")
            .query_async(conn)
            .await
            .map_err(io::Error::other)?;
        let mut values = values.into_iter();
        if values.next() != Some(Value::Okay) || values.next_back() != Some(Value::Okay) {
            return Err(io::Error::other("WATCH or MULTI was not accepted"));
        }
        let mut satisfied = true;
        for condition in tx.conditions {
            satisfied &= match condition {
                Condition::Missing(_) => values.next() == Some(Value::Int(0)),
                Condition::Exists(_) => values.next() == Some(Value::Int(1)),
                Condition::ValueEquals(_, v) => values.next() == Some(Value::BulkString(v)),
                Condition::LengthEquals(_, n) => {
                    let exists = values.next();
                    let len = values.next();
                    exists == Some(Value::Int(1))
                        && matches!(len, Some(Value::Int(v)) if u64::try_from(v) == Ok(n))
                }
            };
        }
        if !satisfied {
            cmd("DISCARD")
                .query_async::<()>(conn)
                .await
                .map_err(io::Error::other)?;
            return Ok(TransactionOutcome::Conflict);
        }
        let mut mutations = redis::pipe();
        let count = tx.mutations.len();
        for mutation in tx.mutations {
            match mutation {
                Mutation::Put(k, v) => {
                    if v.len() as u64 > LIMIT {
                        return Err(io::ErrorKind::InvalidInput.into());
                    }
                    mutations.cmd("SET").arg(self.key(&k)).arg(v);
                }
                Mutation::Delete(k) => {
                    mutations.cmd("DEL").arg(self.key(&k));
                }
                Mutation::Append(k, v) => {
                    let Some(Value::Int(current)) = values.next() else {
                        return Err(io::Error::other("invalid STRLEN reply"));
                    };
                    check_append(current, v.len())?;
                    mutations.cmd("APPEND").arg(self.key(&k)).arg(v);
                }
            }
        }
        // WAITAOF follows EXEC on the very same connection, outside MULTI.
        let responses: Vec<Value> = mutations
            .cmd("EXEC")
            .cmd("WAITAOF")
            .arg(1)
            .arg(0)
            .arg(5000)
            .query_async(conn)
            .await
            .map_err(io::Error::other)?;
        // redis-rs extracts server errors recursively, including individual
        // EXEC elements. Validate the rest of the response framing here.
        let [queued @ .., exec, Value::Array(sync)] = responses.as_slice() else {
            return Err(io::Error::other("malformed Redis commit reply"));
        };
        if queued.len() != count
            || !queued
                .iter()
                .all(|v| matches!(v, Value::SimpleString(s) if s == "QUEUED"))
        {
            return Err(io::Error::other("Redis mutation was not queued"));
        }
        match exec {
            Value::Nil => Ok(TransactionOutcome::Conflict),
            Value::Array(replies)
                if replies.len() == count
                    && matches!(sync.as_slice(), [Value::Int(1), Value::Int(_)]) =>
            {
                Ok(TransactionOutcome::Applied(CommitReceipt::durable()))
            }
            _ => Err(io::Error::other("Redis transaction durability unconfirmed")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_limit_includes_existing_bytes() {
        let max = LIMIT as i64;
        assert!(check_append(max - 1, 1).is_ok());
        assert!(check_append(max, 0).is_ok());
        assert!(check_append(max, 1).is_err());
        assert!(check_append(0, LIMIT as usize + 1).is_err());
        assert!(check_append(-1, 1).is_err());
    }

    #[test]
    fn memorydb_endpoint_requires_verified_service_tls() {
        let valid = "rediss://clustercfg.db.id.memorydb.us-east-1.amazonaws.com:6379";
        let check = |s: &str| {
            s.into_connection_info()
                .is_ok_and(|info| validate_endpoint(&info).is_ok())
        };
        assert!(check(valid));
        for bad in [
            valid.replace("rediss:", "redis:"),
            format!("{valid}/#insecure"),
            format!("{valid}/1"),
            valid.replace(".memorydb.", ".fake-memorydb."),
            valid.replace(".memorydb.", ".cache."),
            valid.replace(".com:", ".com.example.org:"),
            "rediss://127.0.0.1".to_owned(),
        ] {
            assert!(!check(&bad), "{bad}");
        }
    }

    #[test]
    fn memorydb_routes_only_to_owning_primary() {
        use Value::{Array, Int};
        let string = |s: &str| Value::BulkString(s.as_bytes().to_vec());
        let range = |start, end, host: &str, metadata| {
            Array(vec![
                Int(start),
                Int(end),
                Array(vec![string(host), Int(6379), string("id"), Array(metadata)]),
                Array(vec![string("replica"), Int(6379)]),
            ])
        };
        let ranges = [
            range(0, 999, "first", vec![]),
            range(
                1000,
                2000,
                "10.0.0.1",
                vec![string("hostname"), string("second")],
            ),
            range(2001, 3000, "third", vec![string("hostname"), string("")]),
        ];
        let names = |slot| nodes_for(slot, &ranges).unwrap();
        assert_eq!(names(999)[0].0, "first");
        let second = [("second".to_owned(), 6379), ("replica".to_owned(), 6379)];
        assert_eq!(names(1000), second);
        assert_eq!(names(3000)[0].0, "third");
        assert!(nodes_for(3001, &ranges).is_err());
        let broken = [Array(vec![
            Int(0),
            Int(9),
            Array(vec![]),
            Array(vec![string("replica"), Int(6379)]),
        ])];
        assert!(nodes_for(1, &broken).is_err());
    }

    /// A scripted node. `writes` is None for one that never answers a write,
    /// like a primary cut off from its log, or the reply to send.
    fn node(
        listener: std::net::TcpListener,
        view: [u16; 2],
        writes: Option<&'static str>,
    ) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
        use std::io::{BufRead, Read, Write};
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let connections = count.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut out = stream.unwrap();
                connections.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::spawn(move || {
                    let mut input = std::io::BufReader::new(out.try_clone().unwrap());
                    let number = |input: &mut std::io::BufReader<_>| {
                        let mut line = String::new();
                        input.read_line(&mut line).ok()?;
                        line.trim().get(1..)?.parse::<usize>().ok()
                    };
                    while let Some(n) = number(&mut input) {
                        let mut words = vec![];
                        for _ in 0..n {
                            let mut word = vec![0; number(&mut input).unwrap() + 2];
                            input.read_exact(&mut word).unwrap();
                            word.truncate(word.len() - 2);
                            words.push(String::from_utf8_lossy(&word).to_uppercase());
                        }
                        let bulk = |s: &str| format!("${}\r\n{s}\r\n", s.len());
                        let second = words.get(1).map_or("", |s| s.as_str());
                        let reply = match (words[0].as_str(), second) {
                            ("CLUSTER", "KEYSLOT") => ":5\r\n".into(),
                            ("CLUSTER", "SLOTS") => {
                                let [a, b] = view
                                    .map(|port| format!("*2\r\n{}:{port}\r\n", bulk("127.0.0.1")));
                                format!("*1\r\n*4\r\n:0\r\n:16383\r\n{a}{b}")
                            }
                            ("INFO", "MEMORY") => bulk("maxmemory_policy:noeviction\r\n"),
                            ("INFO", _) => bulk("role:master\r\n"),
                            ("EVAL", _) => match writes {
                                Some(reply) => reply.into(),
                                None => continue,
                            },
                            _ => "+OK\r\n".into(),
                        };
                        if out.write_all(reply.as_bytes()).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        count
    }

    /// The old primary answers first, still calls itself the primary and names
    /// the new one as its replica. Reopening must not depend on its recovery.
    #[tokio::test]
    async fn stale_primary_leads_to_the_promoted_replica() {
        for stale in [None, Some("-CLUSTERDOWN The cluster is down\r\n")] {
            let bind = || std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let (old, new) = (bind(), bind());
            let port = |l: &std::net::TcpListener| l.local_addr().unwrap().port();
            let (a, b) = (port(&old), port(&new));
            node(old, [a, b], stale);
            node(new, [b, a], Some(":1\r\n"));
            let seed = format!("redis://127.0.0.1:{a}");
            let started = std::time::Instant::now();
            let kv = RedisKv::locate(
                seed.as_str().into_connection_info().unwrap(),
                "p".into(),
                |_| Ok(()),
            )
            .await
            .unwrap();
            // Without waiting out a single limit on the old primary.
            assert!(started.elapsed() < PROBE);
            assert!(kv.compare_exchange("k", None, vec![1]).await.unwrap());
        }
    }

    /// The pattern seen on AWS. A surviving node still names the old primary,
    /// which accepts nothing any more, while the promoted node knows better.
    #[tokio::test]
    async fn unreachable_primary_does_not_delay_the_promoted_one() {
        let bind = || std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = |l: &std::net::TcpListener| l.local_addr().unwrap().port();
        // Connections to this one wait in the backlog without any reply.
        let dead = bind();
        let (seed, new) = (bind(), bind());
        let (a, b, c) = (port(&dead), port(&new), port(&seed));
        node(seed, [a, b], None);
        node(new, [b, a], Some(":1\r\n"));
        let url = format!("redis://127.0.0.1:{c}");
        let started = std::time::Instant::now();
        let info = url.as_str().into_connection_info().unwrap();
        let kv = RedisKv::locate(info, "p".into(), |_| Ok(())).await.unwrap();
        assert!(started.elapsed() < PROBE);
        assert!(kv.compare_exchange("k", None, vec![1]).await.unwrap());
    }

    /// Nodes naming each other must not keep discovery running, and the error
    /// has to say what failed where.
    #[tokio::test]
    async fn failed_discovery_ends_and_explains_itself() {
        let bind = || std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (x, y) = (bind(), bind());
        let port = |l: &std::net::TcpListener| l.local_addr().unwrap().port();
        let (a, b) = (port(&x), port(&y));
        let down = Some("-CLUSTERDOWN down\r\n");
        let counts = [node(x, [a, b], down), node(y, [b, a], down)];
        let seed = format!("redis://127.0.0.1:{a}");
        let info = || seed.as_str().into_connection_info().unwrap();
        let error = RedisKv::locate(info(), "p".into(), |_| Ok(())).await;
        let text = error.err().unwrap().to_string();
        for port in [a, b] {
            assert!(text.contains(&format!("primary 127.0.0.1:{port} named by")));
        }
        assert!(text.contains("ClusterDown"), "{text}");
        for count in counts {
            assert!(count.load(std::sync::atomic::Ordering::SeqCst) <= 3);
        }
        // A forbidden address is never contacted.
        let refuse = |_: &ConnectionInfo| Err(io::ErrorKind::InvalidInput.into());
        assert!(RedisKv::locate(info(), "p".into(), refuse).await.is_err());
    }

    #[tokio::test]
    #[ignore = "requires the disposable cluster from gate-redis.sh"]
    async fn memorydb_cluster_protocol() {
        let url = std::env::var("YESNO_TEST_REDIS").unwrap();
        let info = || url.as_str().into_connection_info().unwrap();
        let mut admin = connect_node(info(), RESPONSE).await.unwrap();
        let prefix = memorydb_prefix("{}orders{west}");
        assert_ne!(prefix, memorydb_prefix("{}orders{east}"));
        assert_eq!(
            discover(&mut admin, &prefix).await.unwrap(),
            [("localhost".into(), 6380)]
        );
        // Only this private test supplies a local connection in place of AWS.
        let open = || async {
            RedisKv::checked(
                connect_node(info(), RESPONSE).await.unwrap(),
                Mode::MemoryDb,
                prefix.clone(),
            )
            .await
        };
        let kv = open().await.unwrap();
        let tx = || Transaction {
            conditions: vec![Condition::Missing("root".into())],
            mutations: vec![
                Mutation::Append("tail{1}".into(), vec![0, 255]),
                Mutation::Put("root".into(), vec![42]),
            ],
        };
        let TransactionOutcome::Applied(receipt) = kv.transact(tx()).await.unwrap() else {
            panic!()
        };
        kv.sync(receipt).await.unwrap();
        drop(kv);
        let reopened = open().await.unwrap();
        assert!(matches!(
            reopened.transact(tx()).await.unwrap(),
            TransactionOutcome::Conflict
        ));
        assert_eq!(
            reopened
                .get_many(&["tail{1}".into(), "root".into()])
                .await
                .unwrap(),
            vec![Some(vec![0, 255]), Some(vec![42])]
        );
        cmd("ACL")
            .arg("SETUSER")
            .arg("default")
            .arg("-eval")
            .query_async::<()>(&mut admin)
            .await
            .unwrap();
        assert!(reopened
            .compare_exchange("root", Some(vec![42]), vec![2])
            .await
            .is_err());
        assert!(reopened.get("root").await.is_err());
    }

    #[tokio::test]
    #[ignore = "requires an eviction policy on the disposable cluster"]
    async fn memorydb_refuses_eviction() {
        let url = std::env::var("YESNO_TEST_REDIS").unwrap();
        let conn = connect_node(url.as_str().into_connection_info().unwrap(), RESPONSE)
            .await
            .unwrap();
        let result = RedisKv::checked(conn, Mode::MemoryDb, memorydb_prefix("evict")).await;
        assert!(matches!(result,Err(e) if e.to_string().contains("noeviction")));
    }
}
