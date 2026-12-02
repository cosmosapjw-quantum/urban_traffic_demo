#!/usr/bin/env bash
# Rebuild six full trajectories with the integrated binaries. Keep the recorded earlier raw intact.
set -euo pipefail
verify_only=false
if [[ ${1:-} == --verify-only ]]; then verify_only=true; shift; fi
if (( $# != 3 )); then echo "usage: replay_matrix.sh [--verify-only] BASELINE_RAW RELEASE_BIN_DIR OUTPUT" >&2; exit 2; fi
raw=$(realpath "$1")
bins=$(realpath "$2")
out=$(realpath -m "$3")
here=$(cd "$(dirname "$0")" && pwd -P)
workers=${METROFLOW_CAMPAIGN_WORKERS:-2}
case "$workers" in 1|2|3|4|5|6) ;; *) echo "METROFLOW_CAMPAIGN_WORKERS must be 1..6" >&2; exit 2;; esac
if ! "$verify_only"; then mkdir "$out"; fi
replay() {
    local name=$1 city=$2 rule=$3 dir="$out/$1"
    if "$verify_only"; then
        local receipt
        receipt=$("$here/verify_lineage.sh" "$dir")
        [[ "$receipt" == "$(cat "$out/$name.jsonl")" ]]
    else
        "$here/campaign.sh" "$city" "$rule" "$dir" "$bins"
        "$here/verify_lineage.sh" "$dir" > "$out/$name.jsonl"
    fi
    local n f
    for n in 0 1 2 3 4 5; do
        for f in "access_$n.json" "state_$n.json" "manifest_$n.dt5.json" "mm_$n.json" "snapshot_$n.json"; do
            cmp "$raw/$name/$f" "$dir/$f"
        done
        jq -ne --slurpfile a "$raw/$name/day_$n.json" --slurpfile b "$dir/day_$n.json" '
            def physical: [.time_s,.step_s,.run_spec,.model_identity,.original_identity,.manifest_sha256,
                .state_digests,.persons,.vehicles,.product,.multimodal,.road_ledger_by_class,
                .road_totals,.cargo_kg,.integerization,.series_per_minute];
            ($a[0]|physical)==($b[0]|physical)
        ' >/dev/null
    done
}
# Bound live city processes on shared hosts. Default waves contain at most one River day.
pids=()
finish_wave() {
    local pid status=0
    for pid in "${pids[@]}"; do wait "$pid" || status=1; done
    pids=()
    return "$status"
}
for rule in B C3; do
    for entry in valley:valley_weekday_s7 river:river_weekday_s17 coastal:coastal_weekend_s41; do
        name="${rule,,}_${entry%%:*}"
        replay "$name" "${entry#*:}" "$rule" >> "$out/$name.log" 2>&1 &
        pids+=("$!")
        if (( ${#pids[@]} == workers )); then finish_wave; fi
    done
done
finish_wave
echo '36/36 days matched access, five artifacts per epoch, physical receipts and checkpoints' > "$out/verified.txt"
