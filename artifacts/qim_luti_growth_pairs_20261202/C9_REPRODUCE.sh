#!/usr/bin/env bash
# Run from repo root with baseline and candidate binaries and an empty output directory.
set -euo pipefail
before=$(realpath "${1:?baseline QIM binary}")
after=$(realpath "${2:?candidate QIM binary}")
dir=$(realpath "${3:?pC3_ah archive directory}")
out=$(realpath -m "${4:?fresh output directory}")
mkdir "$out"
sha256sum "$before" "$after" "$dir"/{manifest_3.dt5,mm_3}.json > "$out/inputs.sha256"
run_day() {
    local label=$1 bin=$2
    shift 2
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 \
        METROFLOW_QIM_ACCESS_TIMES=25200,28800,43200,63000 \
        METROFLOW_QIM_ACCESS_OUT="$out/$label.access.json" "$@" \
        /usr/bin/time -v -o "$out/$label.time" prlimit --as=8589934592 -- \
        "$bin" "$dir/manifest_3.dt5.json" 86400 "$out/$label.day.json" 28800,43200,86400 \
        "kinematic-wave;admit=offer;mm=$dir/mm_3.json" > "$out/$label.log" 2>&1
}
run_day baseline "$before"
run_day default "$after"
run_day clustered "$after" METROFLOW_QIM_ACCESS_CAR_CLUSTERS=1
cmp "$out/baseline.access.json" "$out/default.access.json"
cmp "$dir/access_3.json" "$out/default.access.json"
python3 "$(dirname "$0")/C9_check.py" "$out" > "$out/C9_check.json"
