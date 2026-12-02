#!/usr/bin/env bash
# Rebuild the verified code states in order from HEAD (L1) with the patch scripts and commit each
# group; the final tree must equal the saved working tree byte for byte.
set -eu
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
S=$R/scripts
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
T=$R/hold_full_tree3
rm -rf $T; mkdir -p $T
cd $WT
git status --porcelain > $T/status.txt
for f in $(git status --porcelain | awk '{print $2}'); do mkdir -p $T/$(dirname $f); cp -a $f $T/$f; done
git checkout -- crates/metroflow-rust
git clean -fdq crates/metroflow-rust/src
commit() { git add -A crates/metroflow-rust; git commit -q -F $R/$1; git log --oneline -1; }
python3 $S/patch_l5_full.py $WT || true
python3 $S/patch_l5_engine.py $WT
cp $R/luti_versions/qim_luti.before_patch_l6_luti.py.rs $WT/crates/metroflow-rust/src/qim_luti.rs
python3 $S/patch_l6_luti.py $WT
commit commit_c1.txt
python3 $S/patch_l2_transit.py $WT
python3 $S/patch_l2_luti.py $WT
python3 $S/patch_l2_testfix.py $WT
commit commit_c2.txt
python3 $S/patch_l4_detour.py $WT
python3 $S/patch_l4_testfix.py $WT
commit commit_c3.txt
python3 $S/patch_l7_roadpatch.py $WT
commit commit_c4.txt
python3 $S/patch_l2_budget.py $WT
python3 $S/patch_l6_perturb.py $WT
python3 $S/patch_l3_weighted.py $WT
python3 $S/patch_l3_weighted_b.py $WT
python3 $S/patch_l3_tests.py $WT
commit commit_c5.txt
python3 $S/patch_l6_c2.py $WT
commit commit_c6.txt
# The rebuilt tree must equal the saved working tree.
for f in $(awk '{print $2}' $T/status.txt); do
  if [ -d $T/$f ]; then diff -r $T/$f $f; else cmp $T/$f $f; fi
done
git status --porcelain
echo REBUILT_EQUAL
