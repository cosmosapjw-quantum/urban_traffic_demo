#!/usr/bin/env bash
set -euo pipefail
stage="$1"; shift
git add -- "$@"
git diff --cached --check
git commit -m "AKM4 E8 $stage: exact stage and original frontier"
git push origin HEAD:refs/heads/research/akm4-foundation-execution-20261130
h=$(git rev-parse HEAD)
test "$h" = "$(git ls-remote origin refs/heads/research/akm4-foundation-execution-20261130|cut -f1)"
printf '%s\t%s\n' "$stage" "$h" >> "$HOME/metroflow_e8_exact_stage_loop_push_20261201.tsv"
