#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_q05_replay_20261205
d=artifacts/q05_native_stream_20261205
p=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_10
target=/home/cosmosapjw/metroflow_q05_replay_target_20261205/release
spec='kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors'
mode="$1"
case "$mode" in
 full) horizon=86400; interval=1800; anchors=28800;;
 prefix) horizon=27000; interval=1800; anchors=21600;;
 *) echo 'unknown run mode' >&2;exit 2;;
esac
dest="$d/$mode"
test ! -e "$dest"
mkdir "$dest"
sha256sum -c "$d/INPUTS.sha256" > "$dest/source_pre.log"
sha256sum "$target/metroflow" "$target/metroflow-qim-run" > "$dest/binaries.sha256"
args=(run --manifest "$p/balanced/manifest.json" --mm "$p/balanced/mm.json" --until "$horizon" --out "$dest/day.json" --stream-interval "$interval" --digest-times "$anchors" --spec "$spec")
if [ "$mode" = prefix ];then args+=(--checkpoint "$dest/state.bin");fi
printf '%q ' "$target/metroflow" "${args[@]}" > "$dest/argv.txt";echo >> "$dest/argv.txt"
set +e
/usr/bin/time -f 'wall_s=%e\nuser_s=%U\nsys_s=%S\npeak_rss_kib=%M\nexit=%x' -o "$dest/time.txt" /usr/bin/timeout --kill-after=10s 7200 /usr/bin/prlimit --as=8589934592 -- /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 "$target/metroflow" "${args[@]}" > "$dest/stream.jsonl" 2> "$dest/stderr.log"
rc=$?
set -e
printf '%s\n' "$rc" > "$dest/exit.txt"
sha256sum -c "$d/INPUTS.sha256" > "$dest/source_post.log"
cat "$dest/time.txt"
test "$rc" -eq 0
sha256sum "$dest/day.json" "$dest/stream.jsonl" > "$dest/outputs.sha256"
if [ "$mode" = prefix ];then
 sha256sum "$dest/state.bin" >> "$dest/outputs.sha256"
 /usr/bin/time -f 'wall_s=%e\npeak_rss_kib=%M\nexit=%x' -o "$dest/resume.time" /usr/bin/timeout --kill-after=10s 7200 /usr/bin/prlimit --as=8589934592 -- /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 "$target/metroflow" run --manifest "$p/balanced/manifest.json" --mm "$p/balanced/mm.json" --until 28800 --out "$dest/resume.json" --resume "$dest/state.bin" --prior-receipt "$dest/day.json" > "$dest/resume.stdout" 2> "$dest/resume.stderr"
 sha256sum "$dest/resume.json" >> "$dest/outputs.sha256"
fi
cat "$dest/outputs.sha256"
