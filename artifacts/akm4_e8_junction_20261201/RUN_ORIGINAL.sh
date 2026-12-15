#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_junction_20261201
source artifacts/akm4_existing_e8_20261130/ORIGINAL_ENV.sh
B="$HOME/research_backups/metroflow_akm4_e8_dictionary_20261201/original-v4-25760.bin"
P=artifacts/akm4_e8_dictionary_20261201/C07_SOURCE_RECOVERY.json
raw="$HOME/metroflow_e8_junction_raw_20261201"
N=target/release/metroflow-native-run
sha256sum -c "$a/C05_BINARY.sha256"
test "$(sha256sum "$B"|cut -d' ' -f1)" = ea388708088a981f7ec39818bb1acd720c2e4d7e802e1ed3f2cdfe3f75f841e2
test "$(sha256sum "$M"|cut -d' ' -f1)" = 2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3
# Actual candidate loads and validates original input internally; pinned previous
# full recovery receipt suffices as restart binding. No new initial state.
set +e
/usr/bin/time -v -o "$raw/original25770.time" timeout 600 prlimit --as=8589934592 -- "${E[@]}" METROFLOW_NATIVE_PACKED_STAGE=1 METROFLOW_NATIVE_STAGE_DICTIONARY=1 METROFLOW_NATIVE_E8_FUSED_HEAD=1 METROFLOW_NATIVE_E8_JUNCTION_CENSUS=1 METROFLOW_NATIVE_SEGMENT_S=10 "$N" "$M" 25770 1 "$raw/result25770.json" "$raw/result25770.bin" "$P" "$B" > "$raw/original25770.stdout" 2> "$raw/original25770.stderr"
rc=$?
set -e
printf '%s\n' "$rc" > "$raw/original25770.exit"
echo "original25770 exit=$rc"
if test -s "$raw/result25770.json"; then
 jq '{status,time_s,segments,failure,checkpoint_sha256,canonical_logical_sha256,wall_s,advance_s,peak_rss_bytes}' "$raw/result25770.json"
fi
cat "$raw/original25770.stderr"
