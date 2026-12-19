#!/bin/bash
# Sequential ABBAAB. Retain interrupted/contended slots and retry the same arm.
# CPU availability is assessed independently of elapsed time or candidate speed.
set -euo pipefail
raw=$(realpath "$1")
q09=$(realpath "$2")
out=$(realpath "$3")
check=$(realpath "$4")
export Q13_IDLE_CHECK="$check"
for lane in coarse fine; do
    bash "$(dirname "$0")/crossover.sh" "$raw" "$q09" "$out" "$lane"
    "$check" "$out" "$lane" > "$out/$lane.json"
    jq -c '[.lane,.sum_median_wall_s,.all_candidate_slots_within_design_limits]' "$out/$lane.json"
done
