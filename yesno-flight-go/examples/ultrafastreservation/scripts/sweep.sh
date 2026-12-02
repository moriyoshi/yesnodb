#!/usr/bin/env bash
# Capacity sweep: run scripts/bench.sh at several peak rates and render one
# report whose first section compares the backends across rates.
#
#   scripts/sweep.sh [--peaks "300 600 900 1200 1500"] [--backends "yesno postgres"]
#                    [--duration 20s] [--scenario onsale-spike] [--mode direct]
#                    [--out results/sweep-<timestamp>] [-- extra spike flags]
set -euo pipefail
cd "$(dirname "$0")/.."

peaks="300 600 900 1200 1500" backends="yesno postgres" duration=20s
scenario=onsale-spike mode=direct
out="results/sweep-$(date +%Y%m%d-%H%M%S)"
extra=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --peaks) peaks=$2; shift 2;;
    --backends) backends=$2; shift 2;;
    --duration) duration=$2; shift 2;;
    --scenario) scenario=$2; shift 2;;
    --mode) mode=$2; shift 2;;
    --out) out=$2; shift 2;;
    --) shift; extra=("$@"); break;;
    *) echo "unknown flag $1" >&2; exit 2;;
  esac
done

failed=0
for p in $peaks; do
  echo "##### peak $p"
  scripts/bench.sh --scenario "$scenario" --peak "$p" --duration "$duration" \
    --backends "$backends" --mode "$mode" --out "$out/p$p" -- "${extra[@]}" || failed=1
done
dirs=()
for p in $peaks; do dirs+=("$out/p$p"); done
./bin/report -title "Capacity sweep: $scenario" -o "$out/report.html" "${dirs[@]}"
[[ $failed == 0 ]] || { echo "one or more runs FAILED verification" >&2; exit 1; }
