#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e1_strict_response_20261201
exec > "$a/C06_VALIDATION.log" 2>&1
sha256sum -c "$a/PLAN_PINS.txt"
sha256sum -c "$a/C01_INPUTS.sha256"
target/release/metroflow-akm3-k04 audit 1 scalar > "$a/C06_K04_NATIVE.json"
for w in 1 2 4; do
  target/release/metroflow-akm3-k04 audit "$w" auto > /tmp/metroflow_k04_native_mode_20261201.json
  cmp "$a/C06_K04_NATIVE.json" /tmp/metroflow_k04_native_mode_20261201.json
  printf 'K04_SCALAR_AUTO_BYTE_IDENTITY workers=%s\n' "$w"
done
python3 artifacts/akm3_k04_aligned_rank_supply_20261129/R07_exact.py > /tmp/metroflow_k04_python_fresh_20261201.json
jq -S . "$a/C06_K04_NATIVE.json" > /tmp/metroflow_k04_expected_20261201.json
jq -S . /tmp/metroflow_k04_python_fresh_20261201.json > /tmp/metroflow_k04_actual_20261201.json
cmp /tmp/metroflow_k04_expected_20261201.json /tmp/metroflow_k04_actual_20261201.json
jq -S . artifacts/akm3_k04_aligned_rank_supply_20261129/R07_exact.json > /tmp/metroflow_k04_frozen_20261201.json
cmp /tmp/metroflow_k04_expected_20261201.json /tmp/metroflow_k04_frozen_20261201.json
printf 'K04_FRESH_AND_FROZEN_PYTHON_SEMANTIC_IDENTITY\n'
target/release/metroflow --bin-dir target/release native k04 audit 4 auto > /tmp/metroflow_k04_control_20261201.json
cmp "$a/C06_K04_NATIVE.json" /tmp/metroflow_k04_control_20261201.json
PYTHONPATH=frontend/src python3 -m metroflow_frontend.dispatch --bin-dir target/release native k04 audit 4 auto > /tmp/metroflow_k04_frontend_20261201.json
cmp "$a/C06_K04_NATIVE.json" /tmp/metroflow_k04_frontend_20261201.json
printf 'K04_NATIVE_CONTROL_AND_PYTHON_FRONTEND_BYTE_IDENTITY\n'
target/release/metroflow-akm4-e1 strict-analytic > "$a/C06_ANALYTIC.json"
if target/release/metroflow-akm3-k04 audit 3 auto > /tmp/metroflow_k04_invalid_20261201.txt 2>&1; then exit 1; fi
if target/release/metroflow-akm4-e1 strict-matrix 3 > /tmp/metroflow_e1_invalid_20261201.txt 2>&1; then exit 1; fi
printf 'UNREGISTERED_WORKER_REJECTED\n'
sha256sum target/release/metroflow target/release/metroflow-akm4-e1 target/release/metroflow-akm3-k04 "$a/C06_K04_NATIVE.json" "$a/C06_ANALYTIC.json" > "$a/C06_BINARY_OUTPUT_PINS.txt"
printf 'C06_VALIDATION_PASS\n'
