#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_exact_stage_loop_20261201
source artifacts/akm4_existing_e8_20261130/ORIGINAL_ENV.sh
P=artifacts/akm4_existing_e8_20261130/C01_recover.json
N=target/release/metroflow-native-run
raw="$HOME/metroflow_e8_exact_stage_loop_raw_20261201"
test -d "$raw"
sha256sum -c "$a/C05_BINARY.sha256"
test "$(sha256sum "$M"|cut -d' ' -f1)" = 2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3
test "$(sha256sum "$B"|cut -d' ' -f1)" = 3f9ce8a967d39c0110fe521f299100d71d2698b10a419cb2dfc0f47c443e54e0
run(){
 local label="$1" secs="$2";shift 2
 set +e
 /usr/bin/time -v -o "$raw/$label.time" timeout "$secs" prlimit --as=8589934592 -- "${E[@]}" METROFLOW_NATIVE_PACKED_STAGE=1 "$@" > "$raw/$label.stdout" 2> "$raw/$label.stderr"
 local rc=$?
 set -e
 printf '%s\n' "$rc" > "$raw/$label.exit"
 echo "$label exit=$rc"
 return "$rc"
}
run recover25750 600 "$N" --recover "$M" "$B" "$raw/recover25750.json" 1
jq -e --slurpfile p "$P" '.status=="RECOVERED_CHECKPOINT_ONLY" and .time_s==25750 and .native_identity==$p[0].native_identity and .canonical_logical_sha256==$p[0].canonical_logical_sha256 and .checkpoint_sha256==$p[0].checkpoint_sha256 and .ledger==$p[0].ledger' "$raw/recover25750.json"
echo source_recovery_exact
if run original25760 600 METROFLOW_NATIVE_SEGMENT_S=10 "$N" "$M" 25760 1 "$raw/result25760.json" "$raw/result25760.bin" "$raw/recover25750.json" "$B"; then
 if jq -e '.status=="EXECUTED_FOR_REVIEW" and .time_s==25760' "$raw/result25760.json"; then
  run recover25760 600 "$N" --recover "$M" "$raw/result25760.bin" "$raw/recover25760.json" 1
  jq -e --slurpfile p "$raw/result25760.json" '.time_s==25760 and .checkpoint_sha256==$p[0].checkpoint_sha256 and .canonical_logical_sha256==$p[0].canonical_logical_sha256 and .ledger==$p[0].ledger' "$raw/recover25760.json"
  run original25780 900 METROFLOW_NATIVE_SEGMENT_S=10 "$N" "$M" 25780 1 "$raw/result25780.json" "$raw/result25780.bin" "$raw/recover25760.json" "$raw/result25760.bin" || true
 fi
fi
echo original_campaign_ended
