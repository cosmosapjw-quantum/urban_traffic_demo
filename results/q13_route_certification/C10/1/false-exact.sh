#!/bin/bash
set -euo pipefail
B=$1
N=$2
dir=$N/n04_route/runs/fixed/coarse
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
r=results/q13_route_certification/C06/1
key=$(awk '$1=="q09-fixed-candidate"{print $2}' "$r/keys.tsv")
zstd -dcq "artifacts/q13_route_certification/raw/$key.zst" | sed -n '1p' > "$scratch/real"
# The submitted Exact claims an extra second for the identical legal path.
jq -c '.route.lower_s+=1|.route.upper_s+=1|.route.replay_cost_s+=1' "$scratch/real" > "$scratch/wrong"
if "$B/metroflow-q13-compare" "$N/input/connected/closure0.manifest.sparse.json" "$dir" "$dir/trips.csv" "$scratch/real" "$scratch/wrong" "$dir/trips.csv" 2>"$scratch/stderr"; then exit 1; fi
grep 'invalid path or bound' "$scratch/stderr"
