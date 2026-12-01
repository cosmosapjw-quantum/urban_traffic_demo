#!/usr/bin/env bash
# F3 verification: unit tests, G5 fixtures and reference, G0 ring search (3,000 seeds),
# release binary copy.
set -u
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
OUT=$RAW/f3
mkdir -p $OUT
cd $WT
git rev-parse HEAD > $OUT/head
( nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 --nocapture ) > $OUT/unit.log 2>&1
echo $? > $OUT/unit.exit
QIM_G5_CASES=$OUT/g5_cases.json nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim_export_g5_cases -- --ignored --test-threads=1 > $OUT/export_g5.log 2>&1
echo $? > $OUT/export_g5.exit
python3 -I tools/research/qim_g5_reference.py $OUT/g5_cases.json $OUT/g5_report.json > $OUT/g5_reference.log 2>&1
echo $? > $OUT/g5_reference.exit
QIM_G0_SEEDS=3000 QIM_G0_REPORT=$OUT/ring_search_3000.json nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib g0_ring_search -- --test-threads=1 --nocapture > $OUT/ring_search_3000.log 2>&1
echo $? > $OUT/ring_search_3000.exit
nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-qim-run > $OUT/build.log 2>&1
echo $? > $OUT/build.exit
cp target/release/metroflow-qim-run $RAW/bin/metroflow-qim-run && sha256sum $RAW/bin/metroflow-qim-run > $OUT/binary.sha256
echo done > $OUT/done
