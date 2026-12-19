#!/bin/bash
set -euo pipefail
B=$(realpath "$1")
RAW=$(realpath "$2")
J=$(realpath "$3")
N=$RAW/q09_prod.3k0VVuDW
Q=results/q13_route_certification
H=results/q10_release_recovery
source_id=9796a40ddd687a58a6e580c072d57bb5b786a6c0
digest(){ sha256sum "$1" | cut -d' ' -f1; }
test "$(digest "$B/metroflow-qim-run")" = "$(cat "$Q/C08/1/final-qim.sha256")"
ulimit -v 8388608
export RAYON_NUM_THREADS=1
unset METROFLOW_QIM_EVENT_FAST
case "$4" in
product)
    prior=/mnt/extdrive/metroflow_q10_recovery_20261214/work/c07_matrix
    hashes=$(realpath "$(dirname "$0")/product-inputs.sha256")
    (cd "$prior"; sha256sum -c "$hashes")
    export PYTHONDONTWRITEBYTECODE=1
    /usr/bin/time -v -o "$J/product.time" "$B/metroflow-q10-product-integration" "$PWD" "$B" "$N" "$prior" "$J/product" "$J/combined.json" "$source_id" "$(digest "$H/C07/2/matrix.json")" "$(digest "$H/C08/2/loto.json")"
    ;;
matrix)
    # A new coarse grid is required here since the linked CPU build changed.
    /usr/bin/time -v -o "$J/matrix.time" "$B/metroflow-q10-city-traffic" . "$B" "$N" "$J/no-reuse" "$J/matrix" "$J/matrix.json" "$source_id" "$(digest "$H/C05/3/timing.json")" "$(digest "$H/C06/2/policy.json")"
    ;;
morphology)
    /usr/bin/time -v -o "$J/morphology.time" "$B/metroflow-q10-morphology" . "$B" "$RAW/osm/fab2" "$J/morphology" "$J/loto.json" "$source_id" "$(digest "$H/R10/1/spec.json")"
    ;;
*) exit 2;;
esac
