#!/usr/bin/env bash
# Fresh native growth trajectory. Binary directory contains the two Rust release executables.
set -euo pipefail
if (( $# < 4 || $# > 5 )); then
    echo "usage: campaign.sh CASE RULE NEW_OUTPUT BIN_DIR [NEW_FROZEN_REPEAT_OUTPUT]" >&2
    exit 2
fi
case_id=$1
rule=$2
case "$case_id" in valley_weekday_s7|river_weekday_s17|coastal_weekend_s41) ;; *) exit 2 ;; esac
case "$rule" in B|C3) ;; *) exit 2 ;; esac
root=$(cd "$(dirname "$0")/../.." && pwd -P)
out=$(realpath -m "$3")
bins=$(realpath "$4")
matrix="$root/scenarios/v1/release_matrix.json"
engine="$bins/metroflow-qim-run"
growth="$bins/metroflow-qim-luti"
test -x "$engine" && test -x "$growth"
mkdir "$out"
printf '{"case":"%s","adapter":"full","rule":"%s","increment":1000,"service":"arterial-high","bridge_urban":false,"tie_z":1.0}\n' "$case_id" "$rule" > "$out/config.json"
sha256sum "$engine" "$growth" "$matrix" > "$out/inputs.sha256"

timed() {
    local stem=$1
    shift
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 /usr/bin/time -f '%e %U %S %M' -o "$stem.resources" \
        prlimit --as=8589934592 -- "$@" > "$stem.stdout" 2> "$stem.stderr"
}
day() {
    local epoch=$1 dst=$2
    local file="$dst/day_$epoch"
    timed "$file" env METROFLOW_QIM_ACCESS_TIMES=25200,28800,43200,63000 \
        METROFLOW_QIM_ACCESS_OUT="$dst/access_$epoch.json" "$engine" "$out/manifest_$epoch.dt5.json" \
        86400 "$file.json" 28800,43200,86400 "kinematic-wave;admit=offer;mm=$out/mm_$epoch.json"
}
timed "$out/init" "$growth" init "$root" "$matrix" "$out/config.json" "$out"
for n in 0 1 2 3 4 5; do
    day "$n" "$out"
    if (( n < 5 )); then
        timed "$out/step_$((n+1))" "$growth" step "$root" "$matrix" "$out" "$n" "$out/access_$n.json" "$out/day_$n.json"
    fi
done
if (( $# == 5 )); then
    repeat=$(realpath -m "$5")
    mkdir "$repeat"
    day 0 "$repeat"
    cmp "$out/access_0.json" "$repeat/access_0.json"
    cmp <(jq -ce '[.state_digests[].sha256]' "$out/day_0.json") <(jq -ce '[.state_digests[].sha256]' "$repeat/day_0.json")
fi
sha256sum -c "$out/inputs.sha256"
