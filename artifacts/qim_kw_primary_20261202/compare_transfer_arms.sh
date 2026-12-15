#!/usr/bin/env bash
# Recheck the scheduler change and grids using the same version-bound case assets.
set -euo pipefail
if (( $# != 3 )); then echo "usage: compare_transfer_arms.sh RAW_ROOT BIN_DIR NEW_RESULTS" >&2; exit 2; fi
raw=$(realpath "$1")
bins=$(realpath "$2")
dst=$(realpath -m "$3")
mkdir "$dst"
for spec in 'river river_weekday_s17' 'coastal coastal_weekend_s41' 'valley valley_weekday_s7'; do
    read -r city case_id <<< "$spec"
    active="$raw/a_$case_id/$case_id"
    old="$raw/dated_$city"
    off="$raw/off_$city"
    cmp "$old/access.json" "$off/access.json"
    "$bins/metroflow-qim-transfer-comparison" "$old/day.json" "$active/full_0/day.json" "$off/day.json" > "$dst/$city.day.json"
    "$bins/metroflow-qim-transfer-comparison" --grid "$active"/refine_{10,5,2_5}/day.json > "$dst/$city.grid.json"
    "$bins/metroflow-qim-access-audit" pair "$old/access.json" "$active/full_0/access_0.json" > "$dst/$city.access.json"
    jq -e '(.closure_residual|fabs)<1e-12 and .composition==0 and .turnover==0 and .newly_observed==0 and .formerly_observed==0' "$dst/$city.access.json" >/dev/null
done
