#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_q05_replay_20261205
d=artifacts/q05_native_spatial_20261205
raw=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204
p="$raw/campaign_v2/long_valley/epoch_10/balanced"
bin="$raw/bin_c05/metroflow-qim-run"
test ! -e "$d/fresh/day.json"
sha256sum -c "$d/INPUTS.sha256" > "$d/fresh/source_pre.log"
set +e
/usr/bin/time -f 'wall_s=%e\nuser_s=%U\nsys_s=%S\npeak_rss_kib=%M\nexit=%x' -o "$d/fresh/time.txt" \
/usr/bin/timeout --kill-after=10s 7200 /usr/bin/prlimit --as=8589934592 -- \
/usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 "$bin" "$p/manifest.json" 28805 "$d/fresh/day.json" 21600,25200,27000,28800 \
"kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;mm=$p/mm.json" > "$d/fresh/stdout.log" 2> "$d/fresh/stderr.log"
rc=$?
set -e
printf '%s\n' "$rc" > "$d/fresh/exit.txt"
sha256sum -c "$d/INPUTS.sha256" > "$d/fresh/source_post.log"
test "$rc" -eq 0
sha256sum "$d/fresh/day.json" > "$d/fresh/day.sha256"
cat "$d/fresh/time.txt" "$d/fresh/day.sha256"
