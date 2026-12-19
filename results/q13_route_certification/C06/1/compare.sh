#!/bin/bash
set -euo pipefail
bin=$1
raw=$2
old=$3
work=$4
mkdir -p "$work/comparisons"
for set in q09 q10 fresh; do
    case $set in
        q09) root=$raw/n04_route/runs; suffix=/coarse ;;
        q10) root=$old; suffix='' ;;
        fresh) root=$work/fresh; suffix='' ;;
    esac
    fixed=$root/fixed$suffix/trips.csv
    for arm in fixed spillback_enroute_on spillback_enroute_off uncontrolled_q08_enroute_on uncontrolled_q08_enroute_off; do
        if [[ $set == q09 && $arm == uncontrolled_q08_enroute_off ]]; then continue; fi
        label=$set-$arm
        dst=$work/comparisons/$label.json
        if [[ ! -e "$work/rows/$label-candidate.key" ]]; then echo "pending $label" >&2; continue; fi
        files=()
        for kind in legacy candidate; do
            key=$(cut -f2 "$work/rows/$label-$kind.key")
            sha256sum -c "$work/rows/$key.sha256" >/dev/null
            files+=("$work/rows/$key.zst")
        done
        "$bin" "$raw/input/connected/closure0.manifest.sparse.json" "$root/$arm$suffix" "$fixed" \
            <(zstd -dcq "${files[0]}") <(zstd -dcq "${files[1]}") "$raw/n04_route/runs/fixed/coarse/trips.csv" > "$dst.partial"
        mv "$dst.partial" "$dst"
    done
done
