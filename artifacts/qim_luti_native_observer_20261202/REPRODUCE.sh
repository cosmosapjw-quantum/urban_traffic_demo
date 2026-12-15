#!/usr/bin/env bash
# Run from the repository root. Inputs are the archived LUTI raw campaign.
set -eu
RAW=${1:?path to LUTI directory}
BASE=${2:?prior fefea5ef native metroflow-qim-run binary}
OUT=${3:?fresh output directory}
mkdir "$OUT"
OUT=$(realpath "$OUT")
RAW=$(realpath "$RAW")
BASE=$(realpath "$BASE")
cargo test --release --locked --offline --features native-cli -p metroflow-rust --lib -- qim transit_plan
cargo build --release --locked --offline --features native-cli -p metroflow-rust --bin metroflow-qim-run --bin metroflow-qim-access-audit
BIN=$PWD/target/release
for workers in 1 4; do
  /usr/bin/time -v -o "$OUT/audit-$workers.time" prlimit --as=8589934592 -- "$BIN/metroflow-qim-access-audit" "$RAW" "$OUT/audit-$workers.json" "$workers"
done
cmp "$OUT/audit-1.json" "$OUT/audit-4.json"
for variant in baseline candidate; do
  b=$BASE
  if test "$variant" = candidate; then b=$BIN/metroflow-qim-run; fi
  d=$OUT/$variant
  mkdir "$d"
  R=$RAW/pC3_ah
  env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_ACCESS_TIMES=25200,28800,43200,63000 METROFLOW_QIM_ACCESS_OUT="$d/access.json" /usr/bin/time -v -o "$d/time.txt" prlimit --as=8589934592 -- "$b" "$R/manifest_3.dt5.json" 86400 "$d/day.json" 28800,43200,86400 "kinematic-wave;admit=offer;mm=$R/mm_3.json"
done
cmp "$OUT/baseline/access.json" "$OUT/candidate/access.json"
sha256sum "$OUT"/{baseline,candidate}/access.json
