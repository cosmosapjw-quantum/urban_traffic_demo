#!/usr/bin/env bash
# Compute bounded full-request accessibility contrasts in Rust. jq only asserts the result contract.
set -euo pipefail
if (( $# != 3 )); then echo "usage: measure_pairs.sh RAW BIN_DIR NEW_RESULTS" >&2; exit 2; fi
raw=$(realpath "$1")
audit=$(realpath "$2")/metroflow-qim-access-audit
dst=$(realpath -m "$3")
mkdir "$dst"
for city in valley river coastal; do
    for rule in b c3; do
        dir="$raw/${rule}_$city"
        "$audit" trajectory "$dir"/access_{0,1,2,3,4,5}.json > "$dst/${rule}_$city.json"
        jq -e '(.transitions|length)==5 and (.telescoping_residual|fabs)<1e-12 and
            ([.endpoint,.transitions[]]|all((.closure_residual|fabs)<1e-12))' "$dst/${rule}_$city.json" >/dev/null
    done
    for source in manifest_0.dt5.json mm_0.json access_0.json; do
        cmp "$raw/b_$city/$source" "$raw/c3_$city/$source"
    done
    "$audit" pair "$raw/b_$city/access_5.json" "$raw/c3_$city/access_5.json" > "$dst/b_to_c3_$city.json"
    jq -e '(.closure_residual|fabs)<1e-12 and .arms[0].ledger.residents==.arms[1].ledger.residents' "$dst/b_to_c3_$city.json" >/dev/null
done
