#!/usr/bin/env bash
# Copy the evidence of the QIM audit into the worktree, assemble the report and write the manifest.
set -eu
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
A=$WT/artifacts/qim_audit_20261201
D=$WT/docs/research/qim_audit_20261201
mkdir -p $A/controls $A/replay $A/bench_c2 $A/bench_c4 $A/step_c3 $A/tests $A/g3 $A/scripts $D
cd $RAW
cp controls_analysis.json r1_summary.json r2_summary.json r4_compare.json r3_stopped.txt $A/controls/
for f in r1_exact r2_noint r3_diag r4_dt5; do xz -9 -c $f.stderr > $A/controls/$f.stderr.xz; [ -f $f.exit ] && cp $f.exit $A/controls/; done
cp manifests.sha256 metroflow-native-run.c1.sha256 metroflow-native-run.c2diag.sha256 $A/controls/
cp replay25770.json replay25770.stderr replay25770.time replay25770.exit replay25770.ckpt_before.sha256 replay25770.ckpt_after.sha256 $A/replay/
cp bench_c2_summary.json $A/bench_c2/bench_summary.json
tar -cJf $A/bench_c2/receipts.tar.xz -C bench_c2 $(cd bench_c2 && ls *.json *.time *.load *.exit head bin.sha256 manifests.sha256 2>/dev/null | grep -v '\.dt5\.json$')
cp bench_c4_summary.json $A/bench_c4/bench_summary.json
tar -cJf $A/bench_c4/receipts.tar.xz -C bench_c4 $(cd bench_c4 && ls *.json *.time *.load *.exit head bin.sha256 manifests.sha256 2>/dev/null | grep -v '\.dt5\.json$')
tar -cJf $A/step_c3/c3a_receipts.tar.xz -C c3a $(cd c3a && ls *.json *.time *.exit *.log c3a.patch.sha256)
cp tests_c2.log tests_c2_export.log reference_c2.log $A/tests/
cp c3a/tests.log $A/tests/tests_c3.log; cp c3a/reference.log $A/tests/reference_c3.log
cp c4/tests.log $A/tests/tests_c4.log; cp c4/reference.log $A/tests/reference_c4.log; cp c4/pyo3_check.log $A/tests/pyo3_check_c4.log
xz -9 -c c4/qim_reference_cases.json > $A/tests/qim_reference_cases_c4.json.xz
cp g3_final.json $A/g3/
cp run_fluid_controls.sh run_r3_diagnostic.sh build_diag.sh diag_accounting.patch run_replay.sh run_tests_c2.sh c3a_check.sh c4a_check.sh c4_chain.sh \
   run_bench_c2.sh run_bench_c3.sh run_bench_c4.sh run_r4_dt5.sh summarize_trace.py analyze_controls.py bench_summary.py g3_compare.py r4_compare.py \
   backup_and_verify.sh make_manifest.py manifest_claims.json assemble_c5.sh $A/scripts/
cp /tmp/qim_HISTORY_AUDIT.md $D/HISTORY_AUDIT.md
cat report_parts/00_head.md report_parts/20_A.md report_parts/30_B.md report_parts/40_C.md report_parts/50_D.md \
    report_parts/60_E.md report_parts/66_E6.md report_parts/70_F.md report_parts/80_G.md > $WT/docs/research/QIM_STRUCTURAL_AUDIT_20261201.md
! grep -n '<<[A-Z0-9_]*>>' $WT/docs/research/QIM_STRUCTURAL_AUDIT_20261201.md
python3 -I make_manifest.py $WT $D/EVIDENCE_MANIFEST.json
du -sh $A $D
