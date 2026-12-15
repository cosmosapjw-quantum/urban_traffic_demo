#!/usr/bin/env bash
# Commit the L1 change alone: save the full working tree, rebuild the L1-only tree from HEAD with the
# L1 patch scripts, commit it with its evidence, then restore the full working tree.
set -eu
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
T=$R/hold_full_tree
rm -rf $T; mkdir -p $T
cd $WT
git status --porcelain > $T/status.txt
for f in $(git status --porcelain | awk '{print $2}'); do mkdir -p $T/$(dirname $f); cp -a $f $T/$f; done
git checkout -- crates/metroflow-rust/src/v1_qim_road.rs crates/metroflow-rust/src/v1_qim_engine.rs crates/metroflow-rust/src/v1_qim_mm.rs \
  crates/metroflow-rust/src/lib.rs crates/metroflow-rust/src/qim_mm_prepare.rs crates/metroflow-rust/Cargo.toml
rm -f crates/metroflow-rust/src/qim_luti.rs crates/metroflow-rust/src/bin/metroflow-qim-luti.rs
python3 $R/scripts/patch_l1_offer.py $WT
python3 $R/scripts/patch_l1_tests.py $WT
python3 $R/scripts/patch_l1_tests_fix.py $WT
python3 $R/scripts/patch_l1_tests_fix2.py $WT
# The L1 tree must equal the saved full tree on every L1-only hunk: compare road (L1 only).
cmp crates/metroflow-rust/src/v1_qim_road.rs $T/crates/metroflow-rust/src/v1_qim_road.rs
E=artifacts/qim_luti_feedback_20261202/l1
mkdir -p $E
cp $R/l1_summary.json $E/
cp $R/lane_l1.sh $R/run_qim.sh $R/build.sh $R/scripts/l1_analyze.py $R/scripts/patch_l1_offer.py $R/scripts/patch_l1_tests.py $R/scripts/patch_l1_tests_fix.py $R/scripts/patch_l1_tests_fix2.py $E/
grep -E 'test |test result' $R/unit_l1c.log > $E/unit_admit_offer.log
grep -E 'test |test result' $R/unit_l6.log > $E/unit_qim_all.log
sha256sum $R/bin/*.l1 | sed "s#$R/bin/##" > $E/BINARIES.sha256
for n in RS_offer.save RS_offer.resume RS_cross RS_birth.save; do cp $R/l1/$n.exit $E/ 2>/dev/null || true; done
cp $R/l1/RS_cross.stderr $E/RS_cross.stderr
python3 - <<EOF
import json
a=json.load(open('$R/l1/CLdyn_offer.json')); b=json.load(open('$R/l1/RS_offer.resume.json'))
out={'continuous': a['state_digests'][-1]['sha256'], 'resumed_from_27000_in_a_fresh_process': b['state_digests'][-1]['sha256'],
     'audit_continuous': a['offer_entry_audit'], 'audit_resumed': b['offer_entry_audit'], 'identity': a['model_identity']}
out['equal']=out['continuous']==out['resumed_from_27000_in_a_fresh_process']
json.dump(out, open('$E/restart_check.json','w'), indent=1)
print(out['equal'])
EOF
git add crates/metroflow-rust/src/v1_qim_road.rs crates/metroflow-rust/src/v1_qim_engine.rs crates/metroflow-rust/src/v1_qim_mm.rs $E
git commit -q -F $R/commit_l1.txt
git log --oneline -1
# Restore the full working tree (L1 + later work).
for f in $(awk '{print $2}' $T/status.txt); do mkdir -p $(dirname $f); cp -a $T/$f $f; done
git status --porcelain | head
