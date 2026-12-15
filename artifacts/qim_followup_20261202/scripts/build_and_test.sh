#!/usr/bin/env bash
# QIM follow-up: release build of the QIM binary and the QIM unit tests (one thread).
# Usage: build_and_test.sh <label>
set -u
LABEL=${1:-baseline}
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
mkdir -p $RAW/logs
cd $WT
git rev-parse HEAD > $RAW/logs/$LABEL.head
git status --short > $RAW/logs/$LABEL.status
( time nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-qim-run ) > $RAW/logs/$LABEL.build.log 2>&1
echo $? > $RAW/logs/$LABEL.build.exit
( time nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 ) > $RAW/logs/$LABEL.test.log 2>&1
echo $? > $RAW/logs/$LABEL.test.exit
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored --test-threads=1 > $RAW/logs/$LABEL.export.log 2>&1
echo $? > $RAW/logs/$LABEL.export.exit
python3 -I tools/research/qim_reference.py /tmp/qim_reference_cases.json > $RAW/logs/$LABEL.reference.log 2>&1
echo $? > $RAW/logs/$LABEL.reference.exit
sha256sum target/release/metroflow-qim-run /tmp/qim_reference_cases.json >> $RAW/logs/$LABEL.reference.log
echo done > $RAW/logs/$LABEL.done
