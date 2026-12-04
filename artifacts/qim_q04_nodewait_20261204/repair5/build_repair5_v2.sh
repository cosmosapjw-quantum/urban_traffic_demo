#!/usr/bin/env bash
set -u
cd /home/cosmosapjw/metroflow_q04_nodewait_20261204
export CARGO_TARGET_DIR=/home/cosmosapjw/metroflow_q04_gridrank_20261204/target
run_check() {
 name="$1"
 shift
 "$@" > "/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/repair5_v2_$name.log" 2>&1
 result=$?
 printf '%s\n' "$result" > "/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/repair5_v2_$name.exit"
 if test "$result" != 0; then return "$result"; fi
}
run_check road cargo test --locked -p metroflow-rust --lib nodewait_ -- --nocapture || exit "$?"
run_check anchors cargo test --locked -p metroflow-rust --lib qim_anchor_clock_ -- --nocapture || exit "$?"
run_check events cargo test --locked -p metroflow-rust --lib qim_event_clock_ -- --nocapture || exit "$?"
run_check campaign cargo test --release --locked -j 4 --features native-cli -p metroflow-rust --bin metroflow-qim-luti -- --nocapture || exit "$?"
run_check build cargo build --release --locked -j 4 --features native-cli -p metroflow-rust --bin metroflow-qim-run --bin metroflow-qim-luti
exit "$?"
