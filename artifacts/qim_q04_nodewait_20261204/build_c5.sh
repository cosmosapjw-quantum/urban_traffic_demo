#!/usr/bin/env bash
set -u
cd /home/cosmosapjw/metroflow_q04_nodewait_20261204
export CARGO_TARGET_DIR=/home/cosmosapjw/metroflow_q04_gridrank_20261204/target
cargo test --locked -p metroflow-rust --lib nodewait_ -- --nocapture > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_green.log 2>&1
r=$?
printf '%s\n' "$r" > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_green.exit
test "$r" = 0 || exit "$r"
cargo test --release --locked -j 4 --features native-cli -p metroflow-rust --bin metroflow-qim-trip-report g5_reference::tests -- --test-threads=1 > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_g5_tests.log 2>&1
r=$?
printf '%s\n' "$r" > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_g5_tests.exit
test "$r" = 0 || exit "$r"
cargo test --release --locked -j 4 --features native-cli -p metroflow-rust --bin metroflow-qim-luti adaptive_growth -- --test-threads=1 > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_campaign_tests.log 2>&1
r=$?
printf '%s\n' "$r" > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_campaign_tests.exit
test "$r" = 0 || exit "$r"
cargo build --release --locked -j 4 --features native-cli -p metroflow-rust --bin metroflow-qim-run --bin metroflow-qim-luti --bin metroflow-qim-trip-report > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_release.log 2>&1
r=$?
printf '%s\n' "$r" > /home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/C05_release.exit
exit "$r"
