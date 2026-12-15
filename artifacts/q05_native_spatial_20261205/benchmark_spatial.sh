#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_q05_replay_20261205
d=artifacts/q05_native_spatial_20261205
p=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_10
read -r cs _ < <(grep -F "  $p/snapshot.json" "$d/INPUTS.sha256")
read -r ms _ < <(grep -F "  $p/balanced/manifest.json" "$d/INPUTS.sha256")
read -r rs _ < "$d/fresh/day.sha256"
bin="$1"; label="$2";shift 2
args=(qim-spatial "$p/snapshot.json" "$cs" "$p/balanced/manifest.json" "$ms" "$d/fresh/day.json" "$rs" "$@")
export RAYON_NUM_THREADS=4
"$bin" "${args[@]}" | cmp - "$d/spatial/valley_fresh.json"
printf '%s\n' "$label" >> "$d/C08_process.tsv"
for _ in 1 2 3 4 5 6 7 8 9; do
 /usr/bin/time -f '%e\t%M' -a -o "$d/C08_process.tsv" "$bin" "${args[@]}" > /dev/null
done
