#!/usr/bin/env bash
# PLAN SCRIPT ONLY. Run later after the corresponding audited/pushed C09 or C10 stage.
# Usage: bash run_phase.sh C09|C10 EXACT_PUSHED_COMMIT FINAL_NATIVE_RECEIPT_JSON [EXTRA_NATIVE_LEDGER_JSON ...]
# All producers/raw writers must be quiescent. This never edits the source worktree.
set -euo pipefail
phase=${1:?C09 or C10 required}
expected_commit=${2:?exact pushed commit required}
final_receipt=${3:?final native receipt path required}
case "$phase" in C09|C10) ;; *) exit 2 ;; esac
[ -f "$final_receipt" ]
extra_ledgers=(--extra-ledger "$final_receipt")
for ledger in "${@:4}"; do
    [ -f "$ledger" ]
    extra_ledgers+=(--extra-ledger "$ledger")
done
plan=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan
export PYTHONDONTWRITEBYTECODE=1
export Q04_BACKUP_PHASE="$phase"
python3 -B "$plan/source_chain.py" capture "$phase" "$expected_commit"
if [ "$phase" = C09 ]; then
    python3 -B "$plan/copy_consumed_inputs.py" capture "$plan/closure_inputs.json" "${extra_ledgers[@]}"
else
    python3 -B "$plan/copy_consumed_inputs.py" refresh "$plan/closure_inputs.json" "${extra_ledgers[@]}"
fi
python3 -B "$plan/raw_chain.py" capture "$phase"
# Stop here. Source/raw restore receipts must be inspected and a separate final
# closeout must be written OUTSIDE the sealed RAW roots. No cleanup is automatic.
