#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e1_fallback_native_20261201
cargo test --offline --locked -p metroflow-headless --lib > "$a/C06_HEADLESS.log" 2>&1
cargo build --offline --locked --release -p metroflow-headless --bin metroflow-akm4-e1 --bin metroflow-akm3-k06 > "$a/C06_REPAIR_BUILD.log" 2>&1
/tmp/metroflow_fallback_corruption "$a/C06_header_green" > "$a/C06_HEADER_GREEN.log" 2>&1
inputs=(artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json artifacts/akm2_g06_service_certificate_20261129/C07_service.json artifacts/akm3_k05_owner_checkpoint_20261129/C07_matrix.json artifacts/akm3_k06_timetable_20261129/C07_matrix.json)
for w in 1 2 4; do
  for mode in scalar auto; do
    target/release/metroflow-akm3-k06 audit-receipt "${inputs[@]}" "$w" "$mode" > "$a/C06_K06_${w}_${mode}.json"
  done
done
target/release/metroflow-akm3-k06 audit-receipt-coverage "${inputs[@]}" 4 auto > "$a/C06_K06_COVERAGE_4_auto.json"
PYTHONPATH=frontend/src python3 -m metroflow_frontend.dispatch --bin-dir target/release native k06 audit-receipt "${inputs[@]}" 4 auto > "$a/C06_FRONTEND.json"
rustc --edition=2021 -O "$a/C06_verify.rs" -L dependency=target/release/deps --extern serde_json=target/release/deps/libserde_json-e0cc7a6e2c09bd18.rlib -o /tmp/metroflow_fallback_C06_verify
/tmp/metroflow_fallback_C06_verify > "$a/C06_VERIFY.json"
target/release/metroflow-akm4-e1 affine-matrix 4 > /tmp/metroflow_fallback_C06_old_affine.json
cmp /tmp/metroflow_e1_fallback_baseline.json /tmp/metroflow_fallback_C06_old_affine.json
target/release/metroflow-akm4-e1 affine-refine-probe > /tmp/metroflow_fallback_C06_probe.json
gzip -dc "$a/C05_candidate/e1.stdout.gz" | cmp - /tmp/metroflow_fallback_C06_probe.json
sha256sum /tmp/metroflow_fallback_C06_old_affine.json /tmp/metroflow_fallback_C06_probe.json target/release/metroflow-akm4-e1 target/release/metroflow-akm3-k06 crates/metroflow-headless/src/k06_receipt_audit.rs > "$a/C06_REPLAY_PINS.txt"
