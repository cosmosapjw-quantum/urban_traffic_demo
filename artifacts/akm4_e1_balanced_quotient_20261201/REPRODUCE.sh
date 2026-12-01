#!/usr/bin/env bash
set -euo pipefail
# Run at the project root; choose a NEW output directory.
test "$#" = 1
out="$1"
mkdir "$out"
a=artifacts/akm4_e1_balanced_quotient_20261201
cargo build --offline --locked --release -p metroflow-headless --bin metroflow-akm4-e1
b=target/release/metroflow-akm4-e1
timeout 600 "$b" balanced-quotient-matrix 4 > "$out/MATRIX.json"
cmp "$a/INITIAL_MATRIX.json" "$out/MATRIX.json"
timeout 600 "$b" balanced-localized-ring-matrix 4 > "$out/LOCALIZED.json"
cmp "$a/LOCALIZED_MATRIX.json" "$out/LOCALIZED.json"
for mode in compact expanded; do
 timeout 120 "$b" balanced-ring-standalone "$mode" > "$out/$mode.json"
 cmp "$a/BENCH_${mode}_1.json" "$out/$mode.json"
done
cargo test --offline --locked -p metroflow-headless --lib
