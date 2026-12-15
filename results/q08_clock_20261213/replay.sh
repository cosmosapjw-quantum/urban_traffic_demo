#!/usr/bin/env bash
set -euo pipefail

# Reproducible verification and fresh replay script for results/q08_clock_20261213.
# Modes:
#   ./results/q08_clock_20261213/replay.sh --check
#   ./results/q08_clock_20261213/replay.sh --fresh BINS INPUT CITY_JSON WORK_DIR

REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)
RES_DIR="$REPO_ROOT/results/q08_clock_20261213"

mode="${1:---check}"
case "$mode" in
  --check)
    (cd "$RES_DIR" && sha256sum -c SHA256SUMS)
    (cd "$REPO_ROOT/results/q08_queue_research_20261212" && sha256sum -c SHA256SUMS)
    (cd "$REPO_ROOT/results/q08_event_cost_20261212" && sha256sum -c SHA256SUMS)
    "$REPO_ROOT/target/release/metroflow" plan validate-repo --root "$REPO_ROOT" >/dev/null
    (cd "$REPO_ROOT" && cargo test --offline --locked -p metroflow-control --test q08_clock_separation)
    ;;
  --fresh)
    if [ "$#" -ne 5 ]; then
      echo "usage: $0 --fresh BINS INPUT CITY_JSON WORK_DIR" >&2
      exit 2
    fi
    BINS="$2"
    INPUT="$3"
    CITY_JSON="$4"
    WORK="$5"
    mkdir -p "$WORK"
    unset METROFLOW_QIM_EVENT_FAST
    cd "$REPO_ROOT"
    "$BINS/metroflow-queue-run" "$BINS" "$INPUT" "$WORK/events" events
    "$BINS/metroflow-clock-compare" run "$BINS" "$INPUT" "$WORK/clock_obs" \
      --groups causal,events,anchors --verify-events "$WORK/events/events"
    "$BINS/metroflow-clock-compare" analyze "$BINS" "$INPUT" "$WORK/clock_obs" "$WORK/CLOCK" \
      --official-events "$WORK/events/events"
    "$BINS/metroflow-trip-causes" run "$BINS" "$INPUT" "$WORK/trip_runs"
    "$BINS/metroflow-trip-causes" analyze "$INPUT" "$WORK/trip_runs" "$CITY_JSON" "$WORK/TRIP"
    "$BINS/metroflow-lock-witness" run "$BINS" "$INPUT" "$WORK/LOCK_runs"
    "$BINS/metroflow-lock-witness" analyze "$BINS" "$INPUT" "$WORK/LOCK_runs" "$WORK/clock_obs" "$WORK/LOCK"
    "$BINS/metroflow-grid3" run "$BINS" "$INPUT" "$WORK/GRID3_runs"
    "$BINS/metroflow-grid3" analyze "$INPUT" "$WORK/clock_obs" "$WORK/GRID3_runs" "$WORK/GRID3"
    echo "Fresh replay outputs written under $WORK"
    ;;
  *)
    echo "unknown mode: $mode (expected --check or --fresh)" >&2
    exit 2
    ;;
esac
