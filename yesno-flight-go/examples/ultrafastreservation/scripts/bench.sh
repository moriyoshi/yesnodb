#!/usr/bin/env bash
# Run the reservation benchmark against every backend, one database at a time,
# each on a fresh volume, then render the report.
#
#   scripts/bench.sh [--scenario onsale-spike] [--peak 1000] [--duration 60s]
#                    [--backends "yesno postgres mysql sqlite"] [--mode direct|http|both]
#                    [--out results/<timestamp>] [--keep-up] [-- extra spike flags]
set -euo pipefail
cd "$(dirname "$0")/.."

scenario=onsale-spike peak=1000 duration=60s mode=direct keep_up=0
backends="yesno postgres mysql sqlite"
out="results/$(date +%Y%m%d-%H%M%S)"
extra=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --scenario) scenario=$2; shift 2;;
    --peak) peak=$2; shift 2;;
    --duration) duration=$2; shift 2;;
    --backends) backends=$2; shift 2;;
    --mode) mode=$2; shift 2;;
    --out) out=$2; shift 2;;
    --keep-up) keep_up=1; shift;;
    --) shift; extra=("$@"); break;;
    *) echo "unknown flag $1" >&2; exit 2;;
  esac
done
modes=("$mode"); [[ $mode == both ]] && modes=(direct http)

mkdir -p "$out" bin
go build -o bin/ ./cmd/...
# UFR_COMPOSE_OVERRIDE=deploy/tuned.yaml layers a second compose file on top,
# e.g. to swap in tuned database settings.
compose=(docker compose -f deploy/compose.yaml ${UFR_COMPOSE_OVERRIDE:+-f "$UFR_COMPOSE_OVERRIDE"})
port=18080

db_up() {
  local b=$1
  [[ $b == sqlite ]] && { rm -f "$out"/ufr.db*; return; }
  "${compose[@]}" --profile "$b" down -v --remove-orphans >/dev/null 2>&1 || true
  "${compose[@]}" --profile "$b" up -d --wait >/dev/null
}
db_down() {
  local b=$1
  [[ $b == sqlite || $keep_up == 1 ]] && return
  "${compose[@]}" --profile "$b" down -v >/dev/null 2>&1 || true
}
dsn() { [[ $1 == sqlite ]] && echo "$out/ufr.db" || echo ""; }

failed=0
for m in "${modes[@]}"; do
  for b in $backends; do
    echo "=== $b ($m) ==="
    db_up "$b"
    res="docker:ufr-$b-1"
    if [[ $m == direct ]]; then
      [[ $b == sqlite ]] && res=self
      ./bin/spike -backend "$b" -dsn "$(dsn "$b")" -scenario "$scenario" -peak "$peak" \
        -duration "$duration" -out "$out" -resources "$res" "${extra[@]}" || failed=1
    else
      ./bin/reservd -backend "$b" -dsn "$(dsn "$b")" -listen "127.0.0.1:$port" -reset \
        >"$out/reservd-$b.log" 2>&1 &
      rpid=$!
      for _ in $(seq 1 600); do curl -fs "http://127.0.0.1:$port/admin/info" >/dev/null 2>&1 && break; sleep 0.1; done
      [[ $b == sqlite ]] && res="pid:$rpid"
      ./bin/spike -http "http://127.0.0.1:$port" -scenario "$scenario" -peak "$peak" \
        -duration "$duration" -out "$out" -resources "$res" "${extra[@]}" || failed=1
      kill "$rpid"; wait "$rpid" 2>/dev/null || true
    fi
    db_down "$b"
  done
done
./bin/report -o "$out/report.html" "$out"
[[ $failed == 0 ]] || { echo "one or more runs FAILED verification" >&2; exit 1; }
