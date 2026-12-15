#!/usr/bin/env bash
# Build the QIM binaries of this round and run the QIM unit tests. Usage: build.sh LABEL [BINS...]
set -u
L=$1; shift
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
BINS=${*:-metroflow-qim-run metroflow-qim-mm-prepare metroflow-qim-luti-step}
cd $WT
args=""; for b in $BINS; do args="$args --bin $b"; done
( time nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust $args ) > $R/build_$L.log 2>&1
echo $? > $R/build_$L.exit
for b in $BINS; do cp target/release/$b $R/bin/$b.$L; done
( time nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib -- qim transit_plan ) > $R/unit_$L.log 2>&1
echo $? > $R/unit_$L.exit
echo done > $R/build_$L.done
