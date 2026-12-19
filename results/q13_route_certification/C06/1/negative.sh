#!/bin/bash
# Exercise public replay with a malformed first row, before aggregate generation.
set -euo pipefail
bin=$1
raw=$2
work=$3
arm=$raw/n04_route/runs/fixed/coarse
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for kind in legacy candidate; do
    key=$(cut -f2 "$work/rows/q09-fixed-$kind.key")
    sha256sum -c "$work/rows/$key.sha256" >/dev/null
    zstd -dcq "$work/rows/$key.zst" | sed -n '1p' > "$tmp/$kind"
done
for expr in '.route.trip_id=1' '.route.lower_s=(.route.upper_s+1)' '.route.incumbent_path=[]' '.censored=true' '.regret_s[0]=-1' '.'; do
    jq -c "$expr" "$tmp/candidate" > "$tmp/bad"
    if "$bin" "$raw/input/connected/closure0.manifest.sparse.json" "$arm" "$arm/trips.csv" "$tmp/legacy" "$tmp/bad" "$arm/trips.csv" 2>"$tmp/error"; then exit 1; fi
    printf '%s\t' "$expr"
    cat "$tmp/error"
    case "$expr" in
        .route.trip_id*|.censored*) grep -q 'row identity' "$tmp/error";;
        .route.lower*) grep -q 'invalid path or bound' "$tmp/error";;
        .route.incumbent*) grep -Ei 'path|empty|endpoint' "$tmp/error" >/dev/null;;
        .regret*) grep -q 'regret mismatch' "$tmp/error";;
        .) grep -q 'short legacy' "$tmp/error";;
    esac
done
