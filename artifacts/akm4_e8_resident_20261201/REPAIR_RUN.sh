#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_resident_20261201
raw="$HOME/metroflow_e8_resident_repaired_20261201"
prior="$HOME/metroflow_e8_resident_raw_20261201"
M=artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json
P=artifacts/akm4_existing_e8_20261130/C01_recover.json
B="$HOME/research_backups/metroflow_v03_adaptive_rank_20261128/original-v4-25750.bin"
C="$a/VALLEY_RESIDENT.manifest.json"
N=target/release/metroflow-native-run
E=(env -i "PATH=$PATH" "HOME=$HOME" LC_ALL=C METROFLOW_BUDGET_TRACE=record METROFLOW_TRACE_SOURCE_ATTRIBUTION=off METROFLOW_NATIVE_EXACT_RESTART=1 METROFLOW_NATIVE_LINK_RESUME=1 METROFLOW_NATIVE_COMPACT_WIRE=1 METROFLOW_NATIVE_EVENT_WIRE=1 METROFLOW_EXPERIMENTAL_RECEIVING_LIFETIMES=1 METROFLOW_EXPERIMENTAL_EVENT_INDEX_INCOMING=1 METROFLOW_EXPERIMENTAL_ARC_PAIR_BUDGET=source_pair_only METROFLOW_NATIVE_STREAM_SINKS=1 METROFLOW_NATIVE_STREAM_SOURCE=1 METROFLOW_NATIVE_PACKED_REF=1 METROFLOW_NATIVE_PACKED_EVENTS=1 METROFLOW_NATIVE_MOMENT_DICT=1 METROFLOW_NATIVE_DICTIONARY_WIRE=1 METROFLOW_NATIVE_SEMANTIC_DIGEST=1)
mkdir "$raw"
sha256sum -c "$a/CAPTURE_REPAIR_BINARY.sha256"
test "$(sha256sum "$prior/migrated25750.bin"|cut -d' ' -f1)" = 498f194729a2aeacb78927c2011338b50c79333d0596bf4355342ae1c792ec8c
test "$(sha256sum "$M"|cut -d' ' -f1)" = 2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3
test "$(sha256sum "$B"|cut -d' ' -f1)" = 3f9ce8a967d39c0110fe521f299100d71d2698b10a419cb2dfc0f47c443e54e0
cmp <(jq -S . "$M") <(jq -S 'del(.research_e8_resident_mass_milli)' "$C")
run() {
  local label="$1" secs="$2"; shift 2
  local rc
  set +e
  /usr/bin/time -v -o "$raw/$label.time" timeout "$secs" prlimit --as=8589934592 -- "${E[@]}" "$@" > "$raw/$label.stdout" 2> "$raw/$label.stderr"
  rc=$?
  set -e
  printf '%s\n' "$rc" > "$raw/$label.exit"
  echo "$label exit=$rc"
  return "$rc"
}
jq -e '(.time_s==25750) and (.native_identity|contains("resident-rank-v1:20:10:32"))' "$prior/migrate.json" >/dev/null
echo "prior migrated input checked"
if run first25760 600 METROFLOW_NATIVE_SEGMENT_S=10 "$N" "$C" 25760 1 "$raw/result25760.json" "$raw/result25760.bin" "$prior/migrate.json" "$prior/migrated25750.bin"; then
  if jq -e '.time_s==25760 and .status=="EXECUTED_FOR_REVIEW"' "$raw/result25760.json" >/dev/null; then
    run recovery25760 600 "$N" --recover "$C" "$raw/result25760.bin" "$raw/recover25760.json" 1
    run continuation25800 900 METROFLOW_NATIVE_SEGMENT_S=10 "$N" "$C" 25800 1 "$raw/result25800.json" "$raw/result25800.bin" "$raw/recover25760.json" "$raw/result25760.bin" || true
  fi
fi
echo "bounded campaign ended"
