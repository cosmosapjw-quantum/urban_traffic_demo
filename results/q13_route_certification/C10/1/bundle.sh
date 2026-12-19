#!/bin/bash
set -euo pipefail
N=$1
OLD=$2
W=$3
r=results/q13_route_certification/C06/1
out=artifacts/q13_route_certification/raw
mkdir -p "$out"
pack(){
    local id
    id=$(sha256sum "$1" |cut -d' ' -f1)
    if [[ ! -e $out/$id.zst ]]; then zstd -q -T1 -8 -o "$out/$id.zst" "$1"; fi
    zstd -dcq "$out/$id.zst" | cmp - "$1"
    echo "$id"
}
pack "$N/input/connected/closure0.manifest.sparse.json" > "$out/manifest"
while read -r label key; do
    sha256sum --quiet -c "$W/rows/$key.sha256"
    if [[ ! -f $out/$key.zst ]]; then cp "$W/rows/$key.zst" "$out/"; fi
    cmp "$W/rows/$key.zst" "$out/$key.zst"
    if [[ $label == *-legacy ]]; then continue; fi
    label=${label%-candidate}
    arm=${label#*-}
    case $label in
        q09-*) dir=$N/n04_route/runs/$arm/coarse;;
        q10-*) dir=$OLD/$arm;;
        fresh-*) dir=$W/fresh/$arm;;
    esac
    printf '%s\t%s\t%s\n' "$label" "$(pack "$dir/trips.csv")" "$(pack "$dir/link_traj.json")"
done < "$r/keys.tsv" > "$out/arms.tsv"
for side in on off; do cp "$W/witness/$side.json" "$out/"; done
for dir in "$W"/fresh/*/; do zstd -q -T1 -8 -f "$dir/day.json" -o "$out/day-$(basename "$dir").zst"; done
(cd "$out"; sha256sum *.zst *.json arms.tsv manifest > SHA256SUMS)
