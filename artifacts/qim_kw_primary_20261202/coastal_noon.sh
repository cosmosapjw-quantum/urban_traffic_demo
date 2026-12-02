#!/usr/bin/env bash
# Supplemental preregistered-in-this-round response to an empty 08:00 car cohort.
set -euo pipefail
if (( $# != 3 )); then echo "usage: coastal_noon.sh CASE_OUTPUT_DIR PINNED_ENGINE NEW_OUT" >&2; exit 2; fi
case_dir=$(realpath "$1")
runner=$(realpath "$2")
out=$(realpath -m "$3")
mkdir "$out"
for dt in 10 5 2_5; do
    inputs="$case_dir/dt$dt"
    dst="$out/dt$dt"
    mkdir "$dst"
    sha256sum "$runner" "$inputs/manifest.json" "$inputs/mm.json" > "$dst/inputs.sha256"
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 /usr/bin/time -f '%e %U %S %M' -o "$dst/rusage" \
        timeout --kill-after=10s 7200 prlimit --as=8589934592 -- "$runner" "$inputs/manifest.json" 43200 \
        "$dst/day.json" 43200 "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=$inputs/mm.json" \
        > "$dst/stdout" 2> "$dst/stderr"
    sha256sum --status -c "$dst/inputs.sha256"
done
