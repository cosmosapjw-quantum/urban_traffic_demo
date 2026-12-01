#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_resident_20261201
r="$HOME/metroflow_e8_resident_repaired_20261201"
# Run only after the bounded REPAIR_RUN.sh process has ended.
test -s "$r/first25760.exit"
test -s "$r/result25760.json"
cp "$r/result25760.json" "$a/REPAIRED_FIRST_RECEIPT.json"
cp "$r/first25760.stderr" "$a/REPAIRED_FIRST.stderr"
cp "$r/first25760.time" "$a/REPAIRED_FIRST.time"
cp "$r/first25760.exit" "$a/REPAIRED_FIRST.exit"
sed -n 's/^AKM4_E8_RESIDENT //p' "$a/REPAIRED_FIRST.stderr" | jq -s . > "$a/REPAIRED_FIRST_REMAP.json"
# Identical remap arithmetic across the capture-accounting change;
# diagnostic base/storage charges need not be compared as model outputs.
jq -e --slurpfile prior "$a/FIRST_REMAP.json" 'length==1 and (.[0]|del(.base_charge,.new_retained_charge,.phase_storage_limit))==($prior[0]|del(.base_charge,.new_retained_charge,.phase_storage_limit))' "$a/REPAIRED_FIRST_REMAP.json"
jq -e '.byte_budget==6442450944 and .address_space_limit_bytes==8589934592' "$a/REPAIRED_FIRST_RECEIPT.json"
test "$(sha256sum "$r/result25760.bin"|cut -d' ' -f1)" = "$(jq -r .checkpoint_sha256 "$a/REPAIRED_FIRST_RECEIPT.json")"
if test -f "$r/recover25760.json"; then
 cp "$r/recover25760.json" "$a/REPAIRED_RECOVERY.json"
 cp "$r/recovery25760.time" "$a/REPAIRED_RECOVERY.time"
 cp "$r/recovery25760.exit" "$a/REPAIRED_RECOVERY.exit"
 cmp <(jq -S .ledger "$a/REPAIRED_FIRST_RECEIPT.json") <(jq -S .ledger "$a/REPAIRED_RECOVERY.json")
 jq -e --slurpfile first "$a/REPAIRED_FIRST_RECEIPT.json" '.time_s==25760 and .checkpoint_sha256==$first[0].checkpoint_sha256' "$a/REPAIRED_RECOVERY.json"
fi
if test -f "$r/continuation25800.exit"; then
 cp "$r/continuation25800.stderr" "$a/CONTINUATION.stderr"
 cp "$r/continuation25800.time" "$a/CONTINUATION.time"
 cp "$r/continuation25800.exit" "$a/CONTINUATION.exit"
 sed -n 's/^AKM4_E8_RESIDENT //p' "$a/CONTINUATION.stderr" | jq -s . > "$a/CONTINUATION_REMAP.json"
 if test -f "$r/result25800.json"; then
  cp "$r/result25800.json" "$a/CONTINUATION_RECEIPT.json"
  jq -e '.byte_budget==6442450944 and .address_space_limit_bytes==8589934592' "$a/CONTINUATION_RECEIPT.json"
  test "$(sha256sum "$r/result25800.bin"|cut -d' ' -f1)" = "$(jq -r .checkpoint_sha256 "$a/CONTINUATION_RECEIPT.json")"
 fi
fi
printf 'VERIFY_RESULT_COMPLETED\n'
