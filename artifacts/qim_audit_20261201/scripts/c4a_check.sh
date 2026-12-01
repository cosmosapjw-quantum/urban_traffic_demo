#!/usr/bin/env bash
# Apply the uncommitted qim-road-v2 patch (absolute-ready stop-line rule, in-step bulk marks,
# D/D/1 Lindley test), build, run tests and the reference, then one Valley SQ day and one
# Valley bulk day (experiment X1: does the clamped bulk mark remove the QIM-bulk gridlock?).
set -u
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
B=$RAW/c4a
mkdir -p $B
base64 -d /tmp/qim_c4a.b64 | xz -dc > $B/c4a.patch
sha256sum $B/c4a.patch > $B/c4a.patch.sha256
cd $WT
git apply --check $B/c4a.patch && git apply $B/c4a.patch
nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-qim-run > $B/build.log 2>&1; echo $? > $B/build.exit
cp target/release/metroflow-qim-run $B/metroflow-qim-run.c4a
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 > $B/tests.log 2>&1; echo $? > $B/tests.exit
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored --test-threads=1 > $B/export.log 2>&1
python3 -I tools/research/qim_reference.py /tmp/qim_reference_cases.json > $B/reference.log 2>&1; echo $? > $B/reference.exit
M=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json
for law in spatial-queue v03-bulk; do
  /usr/bin/time -v -o $B/$law.time timeout 3600 prlimit --as=8589934592 -- env -i PATH=$PATH HOME=$HOME LC_ALL=C \
    $B/metroflow-qim-run.c4a $M 86400 $B/$law.json 25500,25600,25700,27000,28800,30000,43200,86400 $law > $B/$law.stdout 2> $B/$law.stderr
  echo $? > $B/$law.exit
done
echo done > $B/DONE
