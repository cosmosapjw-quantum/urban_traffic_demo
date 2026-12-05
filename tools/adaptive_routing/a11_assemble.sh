#!/usr/bin/env bash
# Reassemble the city results from retained native receipts and streams.
# Produces run_manifest.json, summary.json, timeseries.jsonl, route_probe.json and slow_feedback.json.
set -euo pipefail
if [[ $# -ne 2 ]]; then
    echo 'usage: a11_assemble.sh CAMPAIGN_ROOT NEW_OUTPUT_DIR' >&2
    exit 64
fi
repo=$(git -C "$(dirname -- "$0")" rev-parse --show-toplevel)
campaign=$(realpath -- "$1")
destination=$(realpath -m -- "$2")
exec cargo run --offline --locked --quiet --manifest-path "$repo/Cargo.toml" \
    -p metroflow-control --bin metroflow-adaptive-city-readout -- "$repo" "$campaign" "$destination"
