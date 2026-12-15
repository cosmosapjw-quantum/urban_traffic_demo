#!/usr/bin/env bash
# Usage: bash results/q08_event_cost_20261212/replay.sh {check|fresh|archive} NEW_DIR [OLD_ANCHORS FAST_ANCHORS]
# Scientific calculations are confined to native executables.
set -euo pipefail
case "${1:-}" in
    archive) test "$#" = 4;;
    check|fresh) test "$#" = 2;;
    *) echo 'expected check, fresh, or archive' >&2; exit 2;;
esac
dir=$(realpath "$(dirname "$0")")
work=$(realpath -m "$2")
if [ "$1" = archive ];then
    old=$(realpath "$3")
    fast=$(realpath "$4")
fi
mkdir "$work"
cd "$dir/../.."
q="$PWD/results/q08_queue_research_20261212"
(cd "$q" && sha256sum --quiet -c SHA256SUMS)
(cd "$dir" && sha256sum --quiet -c SHA256SUMS)
cargo test --offline --locked -j3 -p metroflow-control --test q08_convergence_dag --test q08_event_record --test q08_event_baseline --bin metroflow-event-abba --bin metroflow-event-compare --bin metroflow-queue-run --bin metroflow-queue-report --bin metroflow-q04-inventory-gap
cargo test --offline --locked -j3 -p metroflow-rust --lib -- event_fast q08_capacity
bin="$PWD/target/release"
case "$1" in
  archive)
    cargo build --offline --locked -j3 --release -p metroflow-control --bin metroflow-event-compare
    "$bin/metroflow-event-compare" "$old" "$fast" > "$work/paired.json"
    cmp "$work/paired.json" "$dir/paired.json";;
  fresh)
    mkdir "$work/input"
    tar --zstd -xf "$q/replay-inputs.tar.zst" -C "$work/input"
    (cd "$work/input" && sha256sum --quiet -c "$q/replay-inputs.sha256")
    cargo build --offline --locked -j3 --release -p metroflow-control -p metroflow-rust \
      --bin metroflow-queue-run --bin metroflow-event-compare --bin metroflow-event-abba \
      --bin metroflow-qim-run --bin metroflow-frozen-prepare --bin metroflow-qim-mm-prepare --bin metroflow-qim-access-audit
    unset METROFLOW_QIM_EVENT_FAST
    "$bin/metroflow-queue-run" "$bin" "$work/input" "$work/control" anchors
    METROFLOW_QIM_EVENT_FAST=1 "$bin/metroflow-queue-run" "$bin" "$work/input" "$work/fast" anchors
    "$bin/metroflow-event-compare" "$work/control/anchors" "$work/fast/anchors" --fresh-control > "$work/paired.json"
    "$bin/metroflow-event-abba" "$bin" "$work/input" "$work/abba";;
esac
printf 'Completed %s in %s\n' "$1" "$work"
