#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/urban_traffic_v03_bottleneck_theory_20261123
D=artifacts/akm3_k14_product_contract_20261130
B=/home/cosmosapjw/research_backups/metroflow_v03_adaptive_rank_20261128/original-v4-25750.bin
H=artifacts/v03_adaptive_rank_20261128/S09_digest_v4.json
M=artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json
R="$D/runs/frontier"
E=(env -i "PATH=$PATH" "HOME=$HOME" LC_ALL=C METROFLOW_BUDGET_TRACE=record METROFLOW_TRACE_SOURCE_ATTRIBUTION=off METROFLOW_NATIVE_EXACT_RESTART=1 METROFLOW_NATIVE_LINK_RESUME=1 METROFLOW_NATIVE_COMPACT_WIRE=1 METROFLOW_NATIVE_EVENT_WIRE=1 METROFLOW_EXPERIMENTAL_RECEIVING_LIFETIMES=1 METROFLOW_EXPERIMENTAL_EVENT_INDEX_INCOMING=1 METROFLOW_EXPERIMENTAL_ARC_PAIR_BUDGET=source_pair_only METROFLOW_NATIVE_STREAM_SINKS=1 METROFLOW_NATIVE_STREAM_SOURCE=1 METROFLOW_NATIVE_PACKED_REF=1 METROFLOW_NATIVE_PACKED_EVENTS=1 METROFLOW_NATIVE_MOMENT_DICT=1 METROFLOW_NATIVE_DICTIONARY_WIRE=1 METROFLOW_NATIVE_SEMANTIC_DIGEST=1)
ulimit -v 8388608
sha256sum "$B" | cut -d' ' -f1 > "$R/source.before.sha256"
test "$(cat "$R/source.before.sha256")" = 3f9ce8a967d39c0110fe521f299100d71d2698b10a419cb2dfc0f47c443e54e0
echo INITIAL_RECOVERY_START
/usr/bin/time -v -o "$R/initial.recovery.time" timeout --kill-after=10s 720s "${E[@]}" target/release/metroflow-native-run --recover "$M" "$B" "$R/initial.recovery.json" 1 > "$R/initial.recovery.stdout" 2> "$R/initial.recovery.stderr"
python3 - "$R/initial.recovery.json" "$H" <<'PY'
import json,sys
a,b=(json.load(open(p)) for p in sys.argv[1:])
for k in ('time_s','native_identity','canonical_logical_sha256','canonical_logical_bytes','checkpoint_sha256','ledger','road_totals','road_class_ledgers'):
 assert a[k]==b[k],k
print('ORIGINAL_25750_RECOVERED_EXACT',a['canonical_logical_sha256'],a['peak_rss_bytes'],flush=True)
PY
echo ORIGINAL_FRONTIER_START
set +e
/usr/bin/time -v -o "$R/result.time" timeout --kill-after=10s 720s "${E[@]}" METROFLOW_NATIVE_SEGMENT_S=10 target/release/metroflow-native-run "$M" 25760 1 "$R/result.json" "$R/result.bin" "$R/initial.recovery.json" "$B" > "$R/result.stdout" 2> "$R/result.stderr"
rc=$?
set -e
printf '%s\n' "$rc" > "$R/result.exit"
sha256sum "$B" | cut -d' ' -f1 > "$R/source.after.sha256"
cmp "$R/source.before.sha256" "$R/source.after.sha256"
test -f "$R/result.json" && test -f "$R/result.bin"
python3 - "$R/result.json" <<'PY'
import json,sys
a=json.load(open(sys.argv[1]));print('FRONTIER',a['status'],a['start_s'],a['time_s'],a['failure'],a['wall_s'],a['peak_rss_bytes'],a['checkpoint_sha256'],flush=True)
PY
/usr/bin/time -v -o "$R/result.recovery.time" timeout --kill-after=10s 720s "${E[@]}" target/release/metroflow-native-run --recover "$M" "$R/result.bin" "$R/result.recovery.json" 1 > "$R/result.recovery.stdout" 2> "$R/result.recovery.stderr"
echo FRONTIER_RECOVERY_FINISHED
echo ORIGINAL_PREFIX_PAIR_START
# Current native campaign is reused as-is; original 20s diagnostic prefixes
# are not 8h refinement or full-day attempts.
set +e
/usr/bin/time -v -o "$D/runs/prefix.time" timeout --kill-after=10s 720s "${E[@]}" target/release/metroflow native campaign . scenarios/v1/release_matrix.json "$D/runs/prefix" target/release/metroflow-frozen-prepare target/release/metroflow-native-run 1 prefix-pair:20 > "$D/runs/prefix.stdout" 2> "$D/runs/prefix.stderr"
rc=$?
set -e
printf '%s\n' "$rc" > "$D/runs/prefix.exit"
python3 - "$D/runs/prefix/RECEIPT.json" <<'PY'
import json,sys
a=json.load(open(sys.argv[1]));print('PREFIX',a['status'],a['completed_full_runs'],[(x['case'],x['status'],x.get('failure'),len(x['runs'])) for x in a['cases']],flush=True)
PY
