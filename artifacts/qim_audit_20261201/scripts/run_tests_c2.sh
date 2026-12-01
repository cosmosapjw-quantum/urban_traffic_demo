#!/usr/bin/env bash
# QIM audit: regression tests for commit C2 on the user's machine (release profile).
set -u
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
cd $WT
git rev-parse HEAD > $RAW/tests_c2.head
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 > $RAW/tests_c2.log 2>&1
echo $? > $RAW/tests_c2.exit
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored --test-threads=1 > $RAW/tests_c2_export.log 2>&1
echo $? > $RAW/tests_c2_export.exit
python3 -I tools/research/qim_reference.py /tmp/qim_reference_cases.json > $RAW/reference_c2.log 2>&1
echo $? > $RAW/reference_c2.exit
sha256sum /tmp/qim_reference_cases.json >> $RAW/reference_c2.log
