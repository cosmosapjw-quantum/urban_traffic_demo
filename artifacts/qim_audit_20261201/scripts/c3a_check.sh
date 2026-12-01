#!/usr/bin/env bash
# Apply the uncommitted qim-road-v1 entry-time fix, build, test, and compare dt=10 vs dt=5 (all three cities).
set -u
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
B=$RAW/c3a
mkdir -p $B
base64 -d /tmp/qim_c3a.patch.xz.b64 | xz -dc > $B/c3a.patch
sha256sum $B/c3a.patch > $B/c3a.patch.sha256
cd $WT
git apply --check $B/c3a.patch && git apply $B/c3a.patch
git diff --stat > $B/diffstat.txt
nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-qim-run > $B/build.log 2>&1; echo $? > $B/build.exit
cp target/release/metroflow-qim-run $B/metroflow-qim-run.c3a
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 > $B/tests.log 2>&1; echo $? > $B/tests.exit
nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored --test-threads=1 > $B/export.log 2>&1
python3 -I tools/research/qim_reference.py /tmp/qim_reference_cases.json > $B/reference.log 2>&1; echo $? > $B/reference.exit
MAN=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests
for c in valley_weekday_s7 river_weekday_s17 coastal_weekend_s41; do
  for dt in 10 5; do
    if [ $dt = 10 ]; then M=$MAN/$c.dt10.json; else M=$RAW/bench_c2/$c.dt5.json; fi
    /usr/bin/time -v -o $B/sq${dt}_$c.time timeout 3600 prlimit --as=8589934592 -- env -i PATH=$PATH HOME=$HOME LC_ALL=C \
      $B/metroflow-qim-run.c3a $M 86400 $B/sq${dt}_$c.json 43200,86400 spatial-queue > $B/sq${dt}_$c.stdout 2> $B/sq${dt}_$c.stderr
    echo $? > $B/sq${dt}_$c.exit
  done
done
echo done > $B/DONE
