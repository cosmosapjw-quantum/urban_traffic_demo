#!/usr/bin/env bash
# Reproduce the existing Q04 full-day choice observers together with Q05 stream diagnostics.
# Two arms may run in parallel; output directories must already exist and be empty.
set -uo pipefail
repo=/home/cosmosapjw/metroflow_q05_replay_20261205
campaign=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2
native=/home/cosmosapjw/research_backups/metroflow_q05_integration_20261205/bin/metroflow-qim-run
expected=64e88eb2d034929d0858140606ed7c846abd7e66d95c6fcbc3781f9b6b6a58fc
case "${1:-}" in
  baseline) witness=witness_h0a0 ;;
  detour) witness=witness_h1a0 ;;
  *) exit 64 ;;
esac
arm=$1
dir=$repo/artifacts/q05_integration_20261205/runs/$arm
manifest=$campaign/$witness/epoch_0/balanced/manifest.json
mm=$campaign/$witness/epoch_0/balanced/mm.json
law="kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off;mm=$mm"
test -d "$dir" && test ! -e "$dir/day.json" && test ! -e "$dir/stream.jsonl" || exit 65
actual=$(sha256sum "$native")
test "${actual%% *}" = "$expected" || exit 66
date -u +%Y-%m-%dT%H:%M:%SZ > "$dir/started_utc.txt"
printf '%s\n' "$actual" > "$dir/native_before.sha256"
/usr/bin/time -v -o "$dir/time.txt" /usr/bin/env -i \
  PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 \
  METROFLOW_QIM_ACCESS_OUT="$dir/access_0.json" \
  METROFLOW_QIM_CHOICE_OBSERVE=1 METROFLOW_QIM_DEST_OBSERVE=1 \
  METROFLOW_QIM_TRIP_TABLE="$dir/trips.csv" METROFLOW_QIM_TRIP_CELLS=1586 \
  /usr/bin/timeout --kill-after=10s 7200 /usr/bin/prlimit --as=8589934592 -- \
  "$native" --stream "$manifest" 86400 "$dir/day.json" 300 27000,28800 "$law" \
  > "$dir/stream.jsonl" 2> "$dir/stderr.log"
result=$?
printf '%s\n' "$result" > "$dir/exit.txt"
sha256sum "$native" > "$dir/native_after.sha256"
date -u +%Y-%m-%dT%H:%M:%SZ > "$dir/finished_utc.txt"
exit "$result"
