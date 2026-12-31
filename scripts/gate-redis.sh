#!/usr/bin/env bash
# Exercise a private, disposable Redis server. No host Redis configuration
# or existing data volumes are used. Restart with the same anonymous volume.
set -euo pipefail
cd "$(dirname "$0")/.."
. "$PWD/scripts/scratch.sh"
redis=redis@sha256:4783bb5c3ecd5a93ce0a779ed2c44d5472043bb2cb7251f5390700748c62e62b
ready() {
    for _ in {1..100}; do
        if docker exec "$cid" redis-cli ping 2>/dev/null | grep -q PONG; then
            YESNO_TEST_REDIS="redis://$(docker port "$cid" 6379/tcp)"
            export YESNO_TEST_REDIS
            if [[ "$YESNO_REDIS_MODE" == native ]]; then
                docker exec "$cid" redis-cli ACL SETUSER default -@scripting | grep -qx OK
            fi
            return
        fi
        sleep 0.1
    done
    docker logs "$cid"
    return 1
}
run_fixture() {
    local output features=redis
    local -a target=(--test redis)
    if [[ "$YESNO_REDIS_MODE" == memorydb ]]; then
        # Exercise provider selection when workspace features enable both.
        features=redis,rustls/aws_lc_rs
        target=(--lib)
    fi
    output=$(cargo test -p "$1" --features "$features" "${target[@]}" "$2" -- --ignored --exact --nocapture) || {
        printf '%s\n' "$output" >&2
        return 1
    }
    printf '%s\n' "$output"
    grep -q 'test result: ok. 1 passed' <<<"$output"
}
run_mode() (
    export YESNO_REDIS_MODE="$1"
    printf 'Redis transaction mode %s\n' "$YESNO_REDIS_MODE"
    cid=$(docker run -d -p 127.0.0.1::6379 "$redis" redis-server --appendonly yes --appendfsync always --save "")
    trap 'docker rm -fv "$cid" >/dev/null' EXIT
    ready
    run_fixture yesno-blob redis_binary_transactions
    run_fixture yesno-blob redis_rejects_wrong_type_before_writes
    if [[ "$YESNO_REDIS_MODE" == native ]]; then
        run_fixture yesno-blob redis_native_watch_and_cancellation
        docker exec "$cid" redis-cli ACL SETUSER default -multi | grep -qx OK
        run_fixture yesno-blob redis_native_requires_multi
        docker exec "$cid" redis-cli ACL SETUSER default +multi | grep -qx OK
    else
        run_fixture yesno-object redis_cross_mode_takeover
    fi
    docker exec "$cid" redis-cli config set appendfsync everysec
    run_fixture yesno-blob redis_refuses_unsafe_policy
    docker exec "$cid" redis-cli config set appendfsync always
    run_fixture yesno-object redis_full_memory_refuses_whole_groups
    interrupt_writer kill_redis true
)
# With appendfsync always, Redis exits instead of replying when it cannot write
# its log. A second container keeps the small volume mounted across the restart
# and frees the space again.
run_full_disk() (
    export YESNO_REDIS_MODE="$1"
    printf 'Redis transaction mode %s with a full disk\n' "$YESNO_REDIS_MODE"
    cid='' holder=''
    volume=$(docker volume create -d local -o type=tmpfs -o device=tmpfs -o o=size=64m,mode=1777)
    trap 'docker rm -f $cid $holder >/dev/null; docker volume rm "$volume" >/dev/null' EXIT
    holder=$(docker run -d -v "$volume:/data" "$redis" sleep infinity)
    cid=$(docker run -d -p 127.0.0.1::6379 -v "$volume:/data" "$redis" redis-server --appendonly yes --appendfsync always --save "")
    ready
    interrupt_writer fill_disk free_disk
)
kill_redis() {
    docker kill --signal=KILL "$cid" >/dev/null
}
fill_disk() {
    if docker exec "$holder" sh -c 'cat /dev/zero > /data/ballast' 2>/dev/null; then
        echo "the volume did not fill up" >&2
        return 1
    fi
    [[ "$(timeout 30 docker wait "$cid")" == 1 ]]
    docker logs "$cid" 2>&1 | grep "recover from AOF write error"
}
free_disk() {
    docker exec "$holder" rm /data/ballast
}
# Run a writer, stop Redis under it with the first command, undo the cause with
# the second and recover from what Redis kept.
interrupt_writer() {
    local work writer
    mkdir -p "$YESNO_SCRATCH_DIR"
    work=$(mktemp -d "$YESNO_SCRATCH_DIR/redis-gate.XXXXXX")
    export YESNO_TEST_ACKS="$work/ack"
    run_fixture yesno-object before_restart &
    writer=$!
    while [[ ! -s "$YESNO_TEST_ACKS" ]]; do
        if ! kill -0 "$writer" 2>/dev/null; then
            wait "$writer"
            exit 1
        fi
        sleep 0.01
    done
    "$1"
    wait "$writer"
    "$2"
    docker start "$cid" >/dev/null
    ready
    run_fixture yesno-object after_restart
}
cargo test -p yesno-blob --features redis --lib
run_mode native
run_mode lua
run_full_disk native
run_full_disk lua

# Single-node Redis Cluster exercises MemoryDB command semantics only.
# A private self-signed certificate lets the test use verified local TLS.
run_memorydb_protocol() (
    export YESNO_REDIS_MODE=memorydb
    mkdir -p "$YESNO_SCRATCH_DIR"
    work=$(mktemp -d "$YESNO_SCRATCH_DIR/memorydb-gate.XXXXXX")
    trap 'rm -f "$work/key.pem"' EXIT
    openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost \
        -addext subjectAltName=DNS:localhost -addext basicConstraints=CA:FALSE \
        -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
    export SSL_CERT_FILE="$work/cert.pem"
    cid=$(docker run -d -p 127.0.0.1::6380 --user "$(id -u):$(id -g)" \
        -v "$work:/data" "$redis" \
        redis-server --port 6379 --tls-port 6380 --tls-cert-file /data/cert.pem \
        --tls-key-file /data/key.pem --tls-ca-cert-file /data/cert.pem --tls-auth-clients no \
        --cluster-enabled yes --cluster-announce-hostname localhost --save "")
    trap 'docker rm -fv "$cid" >/dev/null; rm -f "$work/key.pem"' EXIT
    for _ in {1..100}; do
        if docker exec "$cid" redis-cli ping 2>/dev/null | grep -q PONG; then break; fi
        sleep 0.1
    done
    docker exec "$cid" redis-cli cluster addslotsrange 0 16383 | grep -qx OK
    for _ in {1..100}; do
        if docker exec "$cid" redis-cli cluster info | grep -q cluster_state:ok; then break; fi
        sleep 0.1
    done
    export YESNO_TEST_REDIS="rediss://localhost:$(docker port "$cid" 6380/tcp | cut -d: -f2)"
    docker exec "$cid" redis-cli config set maxmemory-policy allkeys-lru | grep -qx OK
    run_fixture yesno-blob redis_kv::tests::memorydb_refuses_eviction
    docker exec "$cid" redis-cli config set maxmemory-policy noeviction | grep -qx OK
    docker exec "$cid" redis-cli ACL SETUSER default -config -waitaof | grep -qx OK
    run_fixture yesno-blob redis_kv::tests::memorydb_cluster_protocol
)
run_memorydb_protocol

# Run the public MemoryDB constructor in the isolated Redis network namespace.
# Both DNS entries and the TLS trust root exist only inside this test client.
# AOF always stands in for the managed service's durable acknowledgment.
run_memorydb_writer() (
    local work cid binary writer primary
    work=$(mktemp -d "$YESNO_SCRATCH_DIR/memorydb-writer.XXXXXX")
    trap 'rm -f "$work/key.pem" "$work/fixture"' EXIT
    local seed=clustercfg.test.local.memorydb.us-east-1.amazonaws.com
    local node=test.local.memorydb.us-east-1.amazonaws.com
    printf '127.0.0.1 localhost %s %s\n' "$seed" "$node" > "$work/hosts"
    mkdir "$work/replica" "$work/results"
    openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=$node" \
        -addext "subjectAltName=DNS:$seed,DNS:$node" -addext basicConstraints=CA:FALSE \
        -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
    binary=$(cargo test -p yesno-object --features redis --test redis --no-run --message-format=json |
        python3 -c 'import json,sys
exe, = [x["executable"] for x in map(json.loads,sys.stdin) if x.get("executable") and x["target"]["name"] == "redis"]
print(exe)')
    # Pin the exact client binary across the interruption and recovery.
    cp "$binary" "$work/fixture"
    local -a server=(redis-server --tls-cert-file /data/cert.pem --tls-key-file /data/key.pem
        --tls-ca-cert-file /data/cert.pem --tls-auth-clients no --cluster-enabled yes
        --cluster-announce-hostname "$node" --cluster-announce-ip 127.0.0.1
        --appendonly yes --appendfsync always --save "" --repl-diskless-sync-delay 0)
    cid=$(docker run -d --network none --user "$(id -u):$(id -g)" -v "$work:/data" \
        "$redis" \
        "${server[@]}" --port 6379 --tls-port 6380)
    trap 'docker rm -fv "$cid" >/dev/null; rm -f "$work/key.pem" "$work/fixture"' EXIT
    redis_at() {
        docker exec "$cid" redis-cli -p "$@"
    }
    await_redis() {
        local pattern=$1
        shift
        for _ in {1..150}; do
            if redis_at "$@" 2>/dev/null | grep -q "$pattern"; then return; fi
            sleep 0.1
        done
        docker logs "$cid"
        redis_at "$@"
        return 1
    }
    configure_writer_acl() {
        # Only the named user can discover slots and execute scripts. Neither
        # discovery nor the second connection may lose the URL credentials.
        redis_at "$1" ACL SETUSER gate on '>disposable' '~*' +@all -config -waitaof | grep -qx OK
        redis_at "$1" ACL SETUSER default -eval '-cluster|slots' | grep -qx OK
    }
    writer_fixture() {
        local output
        output=$(docker run --rm --network "container:$cid" --user "$(id -u):$(id -g)" \
            -v "$work/hosts:/etc/hosts:ro" -v "$work/cert.pem:/cert.pem:ro" \
            -v "$work/fixture:/fixture:ro" -v "$work/results:/results" \
            -e SSL_CERT_FILE=/cert.pem -e YESNO_REDIS_MODE=memorydb \
            -e "YESNO_TEST_MEMORYDB=rediss://gate:disposable@$seed:6380" -e "YESNO_TEST_NAMESPACE=$scenario" \
            -e "YESNO_TEST_ACKS=/results/$scenario" \
            debian@sha256:a72b4433de1cf7d6bae0c4cee74d0547f58601a643b3375f070c51600d63b6b2 \
            /fixture "$1" --ignored --exact --nocapture) || { printf '%s\n' "$output" >&2; return 1; }
        printf '%s\n' "$output"
        grep -q 'test result: ok. 1 passed' <<<"$output"
    }
    await_redis PONG 6379 ping
    redis_at 6379 cluster addslotsrange 0 16383 | grep -qx OK
    await_redis cluster_state:ok 6379 cluster info
    configure_writer_acl 6379
    local scenario=healthy
    writer_fixture memorydb_group_takeover
    for scenario in restart promotion; do
        echo "Local MemoryDB writer under $scenario"
        if [[ $scenario == promotion ]]; then
            primary=$(redis_at 6379 cluster myid)
            docker exec -d "$cid" "${server[@]}" --dir /data/replica --port 6381 --tls-port 6382
            await_redis PONG 6381 ping
            configure_writer_acl 6381
            redis_at 6381 cluster meet 127.0.0.1 6379 | grep -qx OK
            await_redis "$primary" 6381 cluster nodes
            redis_at 6381 cluster replicate "$primary" | grep -qx OK
            await_redis master_link_status:up 6381 info replication
            await_redis cluster_state:ok 6381 cluster info
        fi
        writer_fixture before_restart &
        writer=$!
        # Promote after a longer run than the hard restart. A marker may
        # briefly be empty while the next acknowledgment is written.
        local minimum=1
        if [[ $scenario == promotion ]]; then minimum=8; fi
        while [[ ! -s "$work/results/$scenario" ]] || [[ $(<"$work/results/$scenario") -lt $minimum ]]; do
            if ! kill -0 "$writer" 2>/dev/null; then wait "$writer"; return 1; fi
            sleep 0.01
        done
        if [[ $scenario == restart ]]; then
            docker kill --signal=KILL "$cid" >/dev/null
            wait "$writer"
            docker start "$cid" >/dev/null
            await_redis cluster_state:ok 6379 cluster info
            configure_writer_acl 6379
        else
            # Graceful promotion synchronizes the replica first. Keep the seed
            # pointed at the demoted primary to require slot rediscovery.
            redis_at 6381 cluster failover | grep -qx OK
            wait "$writer"
            await_redis role:master 6381 info replication
            await_redis role:slave 6379 info replication
            await_redis cluster_state:ok 6381 cluster info
        fi
        writer_fixture after_restart
    done
)
run_memorydb_writer
