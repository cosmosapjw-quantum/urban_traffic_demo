#!/usr/bin/env bash
# Copy the evidence of the LUTI round (small files only) into the worktree's artifact directory and
# write the SHA-256 list of the whole raw directory. Usage: evidence.sh
set -eu
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
A=/home/cosmosapjw/metroflow_qim_luti_20261202/artifacts/qim_luti_feedback_20261202
mkdir -p $A/l2 $A/l3 $A/l4 $A/luti/cfg $A/luti/perturb $A/luti/perturb_c2 $A/scripts
cd $R
cp l2_*.json l2b_*.json $A/l2/
for c in valley river coastal; do
  mkdir -p $A/l2/$c
  cp l2/$c/budget.txt l2/$c/plansb.txt $A/l2/$c/ 2>/dev/null || true
  cp l2/$c/plan*.json l2/$c/*.mm.json.summary.json $A/l2/$c/ 2>/dev/null || true
done
cp l3_summary.json l3_partial.json $A/l3/
grep -E 'WEIGHTED_SOURCE|G0_RING_WEIGHTED|test result|^test .*(weighted|admit_offer|ring)' unit_l3_weighted.log > $A/l3/unit_l3_weighted.extract.txt || true
cp l4_tables.json l4m2_tables.json $A/l4/
mkdir -p $A/l4/m2 $A/l2check $A/luti/perturb_m2 $A/provenance
cp l4m2/*.summary.json l4m2/binary.sha256 $A/l4/m2/
python3 scripts/detour_oracle.py /home/cosmosapjw/metroflow_qim_multimodal_raw_20261202/manifests/valley_weekday_s7.bridge_closure.dt5.json l4m2/closure.arterial-high.detour.mm.json > $A/l4/m2/detour_oracle.arterial-high.txt
python3 scripts/detour_oracle.py /home/cosmosapjw/metroflow_qim_multimodal_raw_20261202/manifests/valley_weekday_s7.bridge_closure.dt5.json l4/closure.arterial-high.detour.mm.json > $A/l4/detour_oracle.before_m2.txt
cp l2check.log l2check/*.json $A/l2check/
cp perturb_m2/*.jsonl $A/luti/perturb_m2/
cp provenance/check.log $A/provenance/
cp l4/*.summary.json $A/l4/ 2>/dev/null || true
cp luti/cfg/*.json $A/luti/cfg/
cp luti/batch*.list $A/luti/
cp luti_batch1.json luti_batch2.json luti_batch3.json luti_batch5.json policy_c2.json policy_b.json policy_b.txt \
   luti_costs.json adapter_compare_o24.json feedback_b.txt replay_pC2_ah_3.log \
   luti_batch6.json luti_batch6.txt policy_c3.json policy_c3.txt policy_c2.txt feedback_c3.txt replay_pC3_ah_3.log $A/luti/
[ -f feedback_c2.txt ] && cp feedback_c2.txt $A/luti/
[ -f access_identity.txt ] && cp access_identity.txt $A/luti/
cp perturb/*.jsonl $A/luti/perturb/ 2>/dev/null || true
cp perturb_c2/*.jsonl $A/luti/perturb_c2/
tar -cJf $A/luti/summaries.tar.xz luti/*/summary_*.json luti/*/binary.sha256 luti/*/*.time
grep -h 'test result' unit_*.log > $A/unit_test_results.txt || true
cp scripts/*.py $A/scripts/
cp *.sh $A/scripts/
find $R -type f ! -name RAW_SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > $R/RAW_SHA256SUMS
cp $R/RAW_SHA256SUMS $A/RAW_SHA256SUMS
(cd $R && sha256sum bin/*.m2 > $A/BINARIES_m2.sha256 && echo "built from commit f348a78e" >> $A/BINARIES_m2.sha256)
du -sh $A
echo evidence-done
