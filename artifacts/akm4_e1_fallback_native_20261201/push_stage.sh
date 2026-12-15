#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e1_fallback_native_20261201
id=$1; shift
receipt=/home/cosmosapjw/metroflow_akm4_e1_fallback_native_push_receipts_20261201.tsv
idx=0
if test -f "$receipt"; then idx=$(wc -l < "$receipt"); fi
if test "$idx" -lt 10; then test "$id" = "R$((idx+1))"; else test "$id" = "C$((idx-9))"; fi
test "$(git branch --show-current)" = research/akm4-foundation-execution-20261130
sha256sum -c "$a/PLAN_PINS.txt" >/dev/null
git add "$a/$id.md" "$@"
git diff --cached --check
git commit -m "$id AKM4 bounded affine refinement and K06 receipt audit"
git push origin HEAD:refs/heads/research/akm4-foundation-execution-20261130
h=$(git rev-parse HEAD)
r=$(git ls-remote origin refs/heads/research/akm4-foundation-execution-20261130|cut -f1)
test "$h" = "$r"
printf '%s\t%s\n' "$id" "$h" >> "$receipt"
