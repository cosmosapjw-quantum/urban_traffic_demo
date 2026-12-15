#!/bin/bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e1_fallback_native_20261201
sha256sum "$a/R07_exact.rs" "$a/R5.md" "$a/R07_WOLFRAM.json" > "$a/R07_BEFORE.sha256"
rustc --version > "$a/R07_BUILD.log"
rustc --edition=2021 -O "$a/R07_exact.rs" -o /tmp/metroflow_e1_fallback_R07 >> "$a/R07_BUILD.log" 2>&1
/tmp/metroflow_e1_fallback_R07 > "$a/R07_EXACT.json"
sha256sum -c "$a/R07_BEFORE.sha256" > "$a/R07_INPUT_VERIFY.log"
sha256sum /tmp/metroflow_e1_fallback_R07 "$a/R07_EXACT.json" > "$a/R07_AFTER.sha256"
cat "$a/R07_EXACT.json"
