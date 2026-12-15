#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_dictionary_20261201
source artifacts/akm4_existing_e8_20261130/ORIGINAL_ENV.sh
B="$HOME/research_backups/metroflow_akm4_e8_exact_stage_loop_20261201/original-v4-25760.bin"
P=artifacts/akm4_e8_exact_stage_loop_20261201/C07_recover25760.json
raw="$HOME/metroflow_e8_dictionary_raw_20261201"
N=target/release/metroflow-native-run
sha256sum -c "$a/C05_BINARY.sha256"
test "$(sha256sum "$B"|cut -d' ' -f1)" = ea388708088a981f7ec39818bb1acd720c2e4d7e802e1ed3f2cdfe3f75f841e2
test "$(sha256sum "$M"|cut -d' ' -f1)" = 2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3
run(){
 local label="$1" secs="$2";shift 2
 set +e
 /usr/bin/time -v -o "$raw/$label.time" timeout "$secs" prlimit --as=8589934592 -- "${E[@]}" METROFLOW_NATIVE_PACKED_STAGE=1 METROFLOW_NATIVE_STAGE_DICTIONARY=1 "$@" > "$raw/$label.stdout" 2> "$raw/$label.stderr"
 local rc=$?
 set -e
 printf '%s\n' "$rc" > "$raw/$label.exit"
 echo "$label exit=$rc"
 return "$rc"
}
run recover25760 600 "$N" --recover "$M" "$B" "$raw/recover25760.json" 1
jq -e --slurpfile p "$P" '.status=="RECOVERED_CHECKPOINT_ONLY" and .time_s==25760 and .native_identity==$p[0].native_identity and .canonical_logical_sha256==$p[0].canonical_logical_sha256 and .checkpoint_sha256==$p[0].checkpoint_sha256 and .ledger==$p[0].ledger and .road_records==$p[0].road_records and (.sealed_access_blocks|add)>0' "$raw/recover25760.json"
echo source_recovery_exact
if run original25770 600 METROFLOW_NATIVE_SEGMENT_S=10 "$N" "$M" 25770 1 "$raw/result25770.json" "$raw/result25770.bin" "$raw/recover25760.json" "$B"; then
 if jq -e '.status=="EXECUTED_FOR_REVIEW" and .time_s==25770' "$raw/result25770.json"; then
  run recover25770 600 "$N" --recover "$M" "$raw/result25770.bin" "$raw/recover25770.json" 1
  jq -e --slurpfile p "$raw/result25770.json" '.time_s==25770 and .checkpoint_sha256==$p[0].checkpoint_sha256 and .canonical_logical_sha256==$p[0].canonical_logical_sha256 and .ledger==$p[0].ledger' "$raw/recover25770.json"
  run original25780 600 METROFLOW_NATIVE_SEGMENT_S=10 "$N" "$M" 25780 1 "$raw/result25780.json" "$raw/result25780.bin" "$raw/recover25770.json" "$raw/result25770.bin" || true
 fi
fi
echo original_campaign_ended
