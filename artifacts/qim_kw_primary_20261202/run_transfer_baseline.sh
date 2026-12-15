#!/usr/bin/env bash
# Matched legacy transfer arm: use a pinned pre-treatment engine, same day inputs.
set -euo pipefail
if (( $# != 4 )); then echo "usage: run_transfer_baseline.sh RUNNER MANIFEST MM_INPUT NEW_OUT" >&2; exit 2; fi
runner=$(realpath "$1")
manifest=$(realpath "$2")
mm=$(realpath "$3")
out=$(realpath -m "$4")
mkdir "$out"
sha256sum "$runner" "$manifest" "$mm" > "$out/inputs.sha256"
env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_ACCESS_OUT="$out/access.json" \
    /usr/bin/time -f '%e %U %S %M' -o "$out/wall_user_sys_maxrssKiB" timeout 7200 \
    prlimit --as=8589934592 -- "$runner" "$manifest" 86400 "$out/day.json" 28800,43200,86400 \
    "kinematic-wave;admit=offer;wait_clock=offer;mm=$mm" > "$out/stdout" 2> "$out/stderr"
sha256sum --status -c "$out/inputs.sha256"
jq -e '.time_s==86400 and .step_s==5 and .model_identity!=null and
    (.state_digests|length)==3 and (.run_spec|contains("wait_clock=offer"))' "$out/day.json" >/dev/null
