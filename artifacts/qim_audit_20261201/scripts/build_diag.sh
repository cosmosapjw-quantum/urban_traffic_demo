#!/usr/bin/env bash
# Build a DIAGNOSTIC-ONLY original-engine binary whose 6 GiB internal accounting
# ceiling may be raised to 12 GiB when METROFLOW_QIM_DIAG_ACCOUNTING_12G=1.
# The patch is never committed: it is applied, built, saved as a file, and reverted.
# Afterwards the committed C2 tree is rebuilt and its metroflow-qim-run digest is
# compared with the binary built before (build reproducibility check).
set -eu
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
cd $WT
test -z "$(git status --porcelain)"
sha256sum target/release/metroflow-qim-run | cut -d' ' -f1 > $RAW/qim_run_c2_first_build.sha256
OLD='    if budget==0||budget>6*1024usize.pow(3){return Err(bad("native byte budget outside 1..6GiB"))}'
NEW='    let diag_cap:usize=if std::env::var("METROFLOW_QIM_DIAG_ACCOUNTING_12G").as_deref()==Ok("1"){12}else{6};
    if budget==0||budget>diag_cap*1024usize.pow(3){return Err(bad("native byte budget outside 1..6GiB"))}'
python3 -I - crates/metroflow-rust/src/v1_engine.rs "$OLD" "$NEW" <<'EOF'
import sys
p,old,new=sys.argv[1:4]
s=open(p).read()
assert s.count(old)==1
open(p,'w').write(s.replace(old,new))
EOF
git diff > $RAW/diag_accounting.patch
nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-native-run > $RAW/build_diag.log 2>&1
cp target/release/metroflow-native-run $RAW/metroflow-native-run.c2diag
sha256sum $RAW/metroflow-native-run.c2diag > $RAW/metroflow-native-run.c2diag.sha256
git checkout -- crates/metroflow-rust/src/v1_engine.rs
test -z "$(git status --porcelain)"
nice -n 5 cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-qim-run --bin metroflow-native-run > $RAW/build_c2_again.log 2>&1
sha256sum target/release/metroflow-qim-run | cut -d' ' -f1 > $RAW/qim_run_c2_second_build.sha256
cmp $RAW/qim_run_c2_first_build.sha256 $RAW/qim_run_c2_second_build.sha256 && echo REBUILD_IDENTICAL > $RAW/rebuild_check.txt || echo REBUILD_DIFFERENT > $RAW/rebuild_check.txt
echo ok > $RAW/build_diag.done
