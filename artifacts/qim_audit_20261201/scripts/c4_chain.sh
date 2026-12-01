#!/usr/bin/env bash
# C4 chain: (1) wait for the c4a check, (2) replace it by the full C4 patch (review fixes),
# build, test, export 32 reference cases, run the reference, check the PyO3 feature build,
# (3) commit C4 if everything passes, (4) stop R3 once its 31,500 s dump is written,
# (5) wait for R4, (6) run the C4 benchmark.
set -u
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
B=$RAW/c4
mkdir -p $B
until [ -f $RAW/c4a/DONE ]; do sleep 10; done
cd $WT
git checkout -- crates/metroflow-rust/src/v1_qim_road.rs tools/research/qim_reference.py
test -z "$(git status --porcelain)" || { echo DIRTY > $B/FAILED; exit 1; }
base64 -d /tmp/qim_c4.b64 | xz -dc > $B/c4.patch
sha256sum $B/c4.patch > $B/c4.patch.sha256
git apply --check $B/c4.patch && git apply $B/c4.patch || { echo APPLY > $B/FAILED; exit 1; }
nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-qim-run --bin metroflow-native-run > $B/build.log 2>&1; echo $? > $B/build.exit
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 > $B/tests.log 2>&1; echo $? > $B/tests.exit
QIM_REFERENCE_CASES=$B/qim_reference_cases.json nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored --test-threads=1 > $B/export.log 2>&1; echo $? > $B/export.exit
python3 -I tools/research/qim_reference.py $B/qim_reference_cases.json > $B/reference.log 2>&1; echo $? > $B/reference.exit
CARGO_TARGET_DIR=$RAW/target_pyo3check nice -n 5 cargo check -j 8 --no-default-features --features python-extension -p metroflow-rust --lib > $B/pyo3_check.log 2>&1; echo $? > $B/pyo3_check.exit
if [ "$(cat $B/build.exit)$(cat $B/tests.exit)$(cat $B/export.exit)$(cat $B/reference.exit)" = "0000" ]; then
  git add crates/metroflow-rust/src tools/research/qim_reference.py
  git commit -q -F /tmp/qim_c4.msg && git rev-parse HEAD > $B/commit.txt
else
  echo TESTS > $B/FAILED; exit 1
fi
# Stop the R3 diagnostic after its 31,500 s dump (enough to cover the 08:30 onset window).
until grep -q '^QIM_CELLS {"end":31500' $RAW/r3_diag.stderr 2>/dev/null || [ -f $RAW/r3_diag.done ]; do
  pgrep -f 'metroflow-native-run.c2diag' > /dev/null || break
  sleep 15
done
pkill -f 'metroflow-native-run.c2diag' && echo "stopped after 31500 dump at $(date +%T)" > $RAW/r3_stopped.txt
until [ -f $RAW/r4_dt5.exit ]; do sleep 15; done
$RAW/run_bench_c4.sh > $RAW/run_bench_c4.out 2>&1
echo done > $B/CHAIN_DONE
