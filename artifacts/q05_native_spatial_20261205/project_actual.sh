#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_q05_replay_20261205
d=artifacts/q05_native_spatial_20261205
base=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2
bin="${METROFLOW_SPATIAL_BIN:-/home/cosmosapjw/metroflow_q05_replay_target_20261205/release/metroflow}"
mode="${1:-verify}"
for case in river coastal valley valley_fresh; do
    city="${case%_fresh}"
    p="$base/long_$city/epoch_10"
    read -r cs _ < <(grep -F "  $p/snapshot.json" "$d/INPUTS.sha256")
    read -r ms _ < <(grep -F "  $p/balanced/manifest.json" "$d/INPUTS.sha256")
    day="$p/day/day.json"
    if [ "$case" = valley_fresh ]; then
        day="$d/fresh/day.json"
        read -r rs _ < "$d/fresh/day.sha256"
    else
        read -r rs _ < <(grep -F "  $day" "$d/INPUTS.sha256")
    fi
    if [ "$mode" = create ]; then
        "$bin" qim-spatial "$p/snapshot.json" "$cs" "$p/balanced/manifest.json" "$ms" "$day" "$rs" > "$d/spatial/$case.json"
    else
        "$bin" qim-spatial "$p/snapshot.json" "$cs" "$p/balanced/manifest.json" "$ms" "$day" "$rs" | cmp - "$d/spatial/$case.json"
    fi
    RAYON_NUM_THREADS=4 "$bin" qim-spatial "$p/snapshot.json" "$cs" "$p/balanced/manifest.json" "$ms" "$day" "$rs" --parallel | cmp - "$d/spatial/$case.json"
    echo "$case scalar/4-thread Rayon byte identity"
done
