#!/bin/bash
# Runs sequentially; reuse only when solver, trips, link trajectory, manifest and fixed IDs match.
set -euo pipefail
bins=$1
raw=$2
old=$3
work=$4
manifest=$raw/input/connected/closure0.manifest.sparse.json
export RAYON_NUM_THREADS=8
mkdir -p "$work/rows"
ulimit -v 8388608
for set in q09 q10 fresh; do
    case $set in
        q09) root=$raw/n04_route/runs; suffix=/coarse ;;
        q10) root=$old; suffix='' ;;
        fresh) root=$work/fresh; suffix='' ;;
    esac
    fixed=$root/fixed$suffix/trips.csv
    for arm in fixed spillback_enroute_on spillback_enroute_off uncontrolled_q08_enroute_on uncontrolled_q08_enroute_off; do
        if [[ $set == q09 && $arm == uncontrolled_q08_enroute_off ]]; then continue; fi
        dir=$root/$arm$suffix
        if [[ $set == fresh ]]; then sha256sum -c "$dir/SHA256SUMS" >/dev/null; fi
        for kind in legacy candidate; do
            bin=$bins/metroflow-q13-rows
            if [[ $kind == legacy ]]; then bin=$bins/examples/q13_legacy_control; fi
            label=$set-$arm-$kind
            key=$(sha256sum "$bin" "$manifest" "$fixed" "$dir/trips.csv" "$dir/link_traj.json" | cut -d ' ' -f1 | sha256sum | cut -d ' ' -f1)
            dst=$work/rows/$key
            if [[ ! -e $dst.sha256 ]]; then
                test ! -e "$dst.zst"
                echo "start $(date -Is) $label $key"
                /usr/bin/time -f 'exit=%x wall_s=%e rss_kib=%M' timeout 7200 "$bin" "$manifest" "$dir" "$fixed" 2> "$dst.log" | zstd -q -T1 -3 -o "$dst.zst"
                zstd -tq "$dst.zst"
                sha256sum "$dst.zst" > "$dst.sha256"
            fi
            sha256sum -c "$dst.sha256" >/dev/null
            printf '%s\t%s\n' "$label" "$key" > "$work/rows/$label.key"
            echo "done $(date -Is) $label $key"
        done
    done
done
