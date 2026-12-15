#!/usr/bin/env bash
set -euo pipefail

# Reproducible verification and fresh replay script for results/q08_perf_20261213 (DAG node PERF).
# Modes:
#   ./results/q08_perf_20261213/replay.sh --check
#   ./results/q08_perf_20261213/replay.sh --fresh BINS INPUT WORK_DIR

REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)
RES_DIR="$REPO_ROOT/results/q08_perf_20261213"

mode="${1:---check}"
case "$mode" in
  --check)
    (cd "$RES_DIR" && sha256sum -c SHA256SUMS)
    (cd "$REPO_ROOT/results/q08_clock_20261213" && sha256sum -c SHA256SUMS)
    (cd "$REPO_ROOT/results/q08_event_cost_20261212" && sha256sum -c SHA256SUMS)
    (cd "$REPO_ROOT/results/q08_queue_research_20261212" && sha256sum -c SHA256SUMS)
    "$REPO_ROOT/target/release/metroflow" plan validate-repo --root "$REPO_ROOT" >/dev/null
    (cd "$REPO_ROOT" && cargo test --offline --locked -p metroflow-control --test q08_perf_crossover)
    ;;
  --fresh)
    if [ "$#" -ne 4 ]; then
      echo "usage: $0 --fresh BINS INPUT WORK_DIR" >&2
      exit 2
    fi
    BINS=$(cd "$2" && pwd)
    INPUT=$(cd "$3" && pwd)
    mkdir -p "$4"
    WORK=$(cd "$4" && pwd)
    unset METROFLOW_QIM_EVENT_FAST
    cd "$REPO_ROOT"
    "$BINS/metroflow-perf-crossover" pilot "$BINS" "$INPUT" "$WORK/runs"
    "$BINS/metroflow-perf-crossover" restart "$BINS" "$INPUT" "$WORK/runs"
    "$BINS/metroflow-perf-crossover" crossover "$BINS" "$INPUT" "$WORK/runs" --grid coarse --end-slot 6
    "$BINS/metroflow-perf-crossover" crossover "$BINS" "$INPUT" "$WORK/runs" --grid fine --end-slot 6
    "$BINS/metroflow-perf-crossover" analyze "$WORK/runs" "$WORK/PERF"
    echo "Fresh PERF outputs written under $WORK/PERF"
    ;;
  *)
    echo "unknown mode: $mode (expected --check or --fresh)" >&2
    exit 2
    ;;
esac
