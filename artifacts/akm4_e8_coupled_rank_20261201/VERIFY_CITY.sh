#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_coupled_rank_20261201
r="$HOME/metroflow_e8_coupled_rank_raw_20261201"
test -s "$r/original25770.exit"
test -s "$r/result25770.json"
cp "$r/result25770.json" "$a/C07_result25770.json"
cp "$r/original25770.exit" "$a/C07_original25770.exit"
cp "$r/original25770.time" "$a/C07_original25770.time"
gzip -n -c "$r/original25770.stdout" > "$a/C07_original25770.stdout.gz"
gzip -n -c "$r/original25770.stderr" > "$a/C07_original25770.stderr.gz"
sed -n 's/^AKM4_E8_EXACT_JUNCTION //p' "$r/original25770.stderr" | jq -s . > "$a/C07_JUNCTION_CENSUS.json"
sed -n 's/^AKM4_E8_RATE_MEMO_NODE //p' "$r/original25770.stderr" | jq -s . > "$a/C07_MEMO_NODES.json"
test "$(sha256sum "$r/result25770.bin"|cut -d' ' -f1)" = "$(jq -r .checkpoint_sha256 "$r/result25770.json")"
jq -e --slurpfile p artifacts/akm4_e8_dictionary_20261201/C07_SOURCE_RECOVERY.json '.native_identity==$p[0].native_identity and .manifest_sha256==$p[0].manifest_sha256 and .byte_budget==6442450944 and .address_space_limit_bytes==8589934592' "$r/result25770.json"
if jq -e '.status=="BLOCKED"' "$r/result25770.json" >/dev/null; then
 jq -e --slurpfile p artifacts/akm4_e8_dictionary_20261201/C07_SOURCE_RECOVERY.json '.time_s==25760 and .segments==0 and .checkpoint_sha256==$p[0].checkpoint_sha256 and .canonical_logical_sha256==$p[0].canonical_logical_sha256 and .ledger==$p[0].ledger' "$r/result25770.json"
fi
test "$(sha256sum "$HOME/research_backups/metroflow_akm4_e8_junction_20261201/original-v4-25760.bin"|cut -d' ' -f1)" = ea388708088a981f7ec39818bb1acd720c2e4d7e802e1ed3f2cdfe3f75f841e2
echo SOURCE_AND_RESULT_BINDING_PASS
