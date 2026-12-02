#!/usr/bin/env bash
set -euo pipefail

project_dir="$(dirname "$(readlink -f "$0")")"
repo_root="$(readlink -f "$project_dir/..")"
. "$repo_root/scripts/scratch.sh"
agent_tmp="$YESNO_SCRATCH_DIR"
mkdir -p "$agent_tmp"
cd "$project_dir"

unformatted="$(gofmt -l .)"
if [[ -n "$unformatted" ]]; then
    printf 'gate-go: gofmt required:\n%s\n' "$unformatted" >&2
    exit 1
fi

go mod tidy -diff
go vet ./...
go vet -tags=integration ./...
TMPDIR="$agent_tmp" go test -race ./...

# The integration suite talks to this exact artifact. A missing or stale daemon
# is therefore a gate failure rather than a skipped test.
cargo build --manifest-path "$repo_root/Cargo.toml" -p yesno-server --bin yesnod
TMPDIR="$agent_tmp" \
YESNODB_TEST_SERVER="$repo_root/target/debug/yesnod" \
    go test -race -tags=integration ./...

# The ultrafastreservation benchmark is a module of its own, because it needs
# database drivers this client does not, so `./...` above never reaches it.
# `gofmt -l .` above does: gofmt walks directories, not modules. Its SQL and
# catalog tests need no services. Its yesno conformance suite runs against the
# daemon built above, which is what keeps the example honest about the server it
# benchmarks. `bash -n` checks its run scripts parse.
example="$project_dir/examples/ultrafastreservation"
(
    cd "$example"
    go mod tidy -diff
    go vet ./...
    TMPDIR="$agent_tmp" go test -race ./...
    bash -n scripts/bench.sh
    bash -n scripts/sweep.sh
)

ufr_dir="$(mktemp -d "$agent_tmp/ufr-yesnod.XXXXXX")"
ufr_port="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
"$repo_root/target/debug/yesnod" --data-dir "$ufr_dir/db" \
    --flight-listen "127.0.0.1:$ufr_port" >"$ufr_dir/yesnod.log" 2>&1 &
ufr_pid=$!
trap 'kill "$ufr_pid" 2>/dev/null; wait "$ufr_pid" 2>/dev/null; rm -rf "$ufr_dir"' EXIT
for _ in $(seq 1 300); do
    if (exec 3<>"/dev/tcp/127.0.0.1/$ufr_port") 2>/dev/null; then
        break
    fi
    if ! kill -0 "$ufr_pid" 2>/dev/null; then
        printf 'gate-go: yesnod for the example exited early:\n' >&2
        cat "$ufr_dir/yesnod.log" >&2
        exit 1
    fi
    sleep 0.1
done
(
    cd "$example"
    UFR_YESNO_ADDR="127.0.0.1:$ufr_port" TMPDIR="$agent_tmp" \
        go test -race -count=1 ./internal/store/yesno/
)
