#!/usr/bin/env bash
# Offline verification of the plan. No product or ledger writes.
set -euo pipefail
D=docs/qim/q17_release_20261228
test -f "$D/DAG.tsv"
t=$(mktemp -d)
trap 'rm -r -- "$t"' EXIT
for src in check minima foundry; do
  rustc --edition=2021 --test "$D/$src.rs" -o "$t/$src.test"
  "$t/$src.test" --test-threads=1
  rustc --edition=2021 -O "$D/$src.rs" -o "$t/$src"
done
"$t/check" check
"$t/check" status
"$t/check" rein > "$t/dry.json"
"$t/foundry"
for grid in coarse fine; do
  "$t/minima" --q16 "results/q16_release/C08/1/${grid}_branches.tsv" > "$t/$grid"
done
cmp "$t/coarse" "$t/fine"
cat "$t/coarse"
grep -Fxq $'table_only\tsufficient\t130\t2\t0\t1=34,7=160' "$t/coarse"
grep -Fxq $'table_only\tsufficient\t32\t1\t1\t5=34' "$t/coarse"
echo 'Verified planning tools and historical controls only.'
