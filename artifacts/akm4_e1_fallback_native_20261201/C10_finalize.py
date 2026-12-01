from pathlib import Path
import hashlib,json,shutil,subprocess
root=Path('/home/cosmosapjw/metroflow_akm4_execution_20261130')
a=root/'artifacts/akm4_e1_fallback_native_20261201'
receipt=Path('/home/cosmosapjw/metroflow_akm4_e1_fallback_native_push_receipts_20261201.tsv')
rows=[line.split('\t') for line in receipt.read_text().splitlines()]
assert [x[0] for x in rows]==[f'R{i}' for i in range(1,11)]+[f'C{i}' for i in range(1,10)]
assert rows[-1][1]==subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
read=lambda f:json.loads((a/f).read_text())
s=read('C07_SUMMARY.json');k=read('C08_k06_runs/summary.json');e=read('C08_E1_BENCHMARK.json');v=read('C06_VERIFY.json');r=read('R07_EXACT.json')
assert s['executed_arms']==30 and k['semantic_matches']==25 and e['all_output_matches'] is True
assert (a/'C09_REVIEW.md').is_file()
for src,dst in [('metroflow_akm4_e1_fallback_native_backup_20261201.sh','C10_BACKUP.sh'),('metroflow_akm4_e1_fallback_native_dedup_20261201.py','C10_DEDUP.py')]:
    shutil.copyfile(Path('/home/cosmosapjw')/src,a/dst)
backup='/home/cosmosapjw/research_backups/metroflow_akm4_e1_fallback_native_20261201'
d={
 'schema':'akm4_existing_e1_refinement_k06_full_audit_v0',
 'authority':'AKM 4.0.0 SSOT',
 'baseline_commit':'917250eddca6b6fd99abd7625e609525dabaed86',
 'normative_planning_commit':'448c2c2984e72378dd79344b715c85f3801795f9',
 'branch':'research/akm4-foundation-execution-20261130',
 'stages':{'theory':10,'coding':10,'order':'R1-R10 before C1-C10','push_receipt':str(receipt),'prior_stage_receipts':[{'stage':x[0],'sha':x[1]} for x in rows],'final_stage_commit':'containing Git commit; external receipt binds final SHA'},
 'existing_node_policy':{'new_nodes':0,'historical_stages':180,'active_cycle':'09','normative_plans_unchanged':True,'original_thresholds_unchanged':True,'original_source_and_caps_unchanged':True},
 'theory':{'status':'DERIVED_SCOPED','theorems':7,'proofs':'R5.md','independent_review':'R06_REVIEW.md','finite_exact_checks':r,'global_binary64_event_monotonicity':'UNRESOLVED','global_hybrid_error_bound':'UNRESOLVED'},
 'e1':{'status':'PARTIAL','candidate':'akm4-e1-affine-refine-v0','production_default_changed':False,'source_and_ordered_rk4_unchanged':True,'matrix':'C07_MATRIX.json.gz','summary':s,'probe':'C06_PROBE_SUMMARY.json','interpretation':'bounded fixed-lattice refinement improves four open d256 p95 differences; unchanged strict CDF/raw pass totals; no common mesoscopic closure or final city integration claim'},
 'k06':{'status':'IMPLEMENTATION_VERIFIED_SCOPED','ported_oracle':'artifacts/akm3_k06_timetable_20261129/C09_independent.py','oracle_sha256':'a902aec0a1b43cef36d5bcd064525309e9aead35d7546abe3e38f9dca26d3526','native_module':'crates/metroflow-headless/src/k06_receipt_audit.rs','complete_audit_validation':v,'architecture':'Rust backend / Python display-dispatch','historical_python_oracle_retained':True,'all_historical_python_migrated':False,'source_census':'C05_INVENTORY.json','census_is_active_computation_count':False,'registry_identity_expected':'037abbd31863880f986674d86fcc3c0ee0433e3e118152d158d5bc7ac4910720'},
 'adversarial_repair':{'finding':'C9-01','status':'RESOLVED','initial_external_false_acceptances':3,'first_repair_regression':{'passed':230,'failed':6,'cause':'historical G06 float totals incorrectly used for newer K06 hash payload'},'final_external_false_acceptances':0,'final_mutations_rejected':3,'evidence':'C06_REPAIR.md'},
 'scoped_regression':{'headless_passed':236,'control_passed':26,'frontend_passed':18,'frontend_subtests_passed':2,'focused_tests_are_included_not_added':True,'full_ci':'NOT_RUN','unrelated_warning':'existing dead_code K14 retained'},
 'performance':{'fresh_processes':40,'repeats_per_mode':5,'k06_modes':k['modes'],'e1_modes':e['modes'],'k06_semantic_matches':25,'k06_native_byte_matches':20,'e1_own_output_matches':15,'scope':'full auditor and small E1 fixture matrix, not city throughput','separate_k06_simd_or_parallel_speedup_demonstrated':False,'recommendation':'one worker for this K06 audit; four workers for refined E1 matrix if measured RSS is acceptable'},
 'review':{'status':'NO_REMAINING_BLOCKING_IMPLEMENTATION_FINDING','evidence':'C09_REVIEW.md'},
 'remaining_nodes':[{'id':'E1','status':'PARTIAL','obligation':'strict raw CDF/rank, common kinetic closure and final integrated revalidation'},{'id':'E8','status':'UNRESOLVED','obligation':'original Valley25750 to25760 decoded-row quota; not retried in this cycle'},{'id':'E9','status':'SEPARATE_AUTHORIZATION_REQUIRED','obligation':'manual full CI, main merge and release'}],
 'remaining_node_count':3,'actionable_existing_nodes':['E1','E8'],'actionable_node_count':2,
 'scoped_reference_fulfilled':['E0','E2','E3','E4','E5','E6','E7'],
 'original_v03':{'full_days_completed':0,'full_days_required':9,'refinements_completed':0,'refinements_required':3,'frontier':25750,'next_frontier':25760,'retried_this_cycle':False},
 'completion_limits':{'full_coupled_city_accepted':False,'common_kinetic_model_selected':False,'release_accepted':False,'main_merged':False,'automatic_next_cycle':False},
 'backup_protocol':{'after_C10_push':True,'new_directory':backup,'restoration_script':'C10_BACKUP.sh','dedup_script':'C10_DEDUP.py','planned_restored_tree_count':158,'planned_redundant_bundle_removal_bytes':70652105,'execution_status_in_this_commit':'external post-push operation; do not infer completion from this plan','actual_restore_evidence':backup+'/DEPENDENCIES.json','actual_dedup_evidence':backup+'/DEDUP_RECEIPT.json','required_base_bundles_preserved':2,'original_checkpoint_preserved':True}
}
(a/'C10_DISPOSITION.json').write_text(json.dumps(d,indent=2)+'\n')
ssot=root/'docs/akm4/RESEARCH_SSOT_KO.md'
heading='## Fixed-node continuation: E1 bounded fallback refinement and full K06 native audit (2026-12-01)'
assert heading not in ssot.read_text()
section='''

## Fixed-node continuation: E1 bounded fallback refinement and full K06 native audit (2026-12-01)

No new node, plan or cycle. Seven direct scoped proofs cover the original speed/cone invariant, fixed global dyadic finite-work bound, real affine-series restriction, empirical CDF atomic limitation, fused sparse source enumeration, exact bounded AVX2/independent indexed parallelism and decimal/directed-cost witness scope. Independent proof review plus737280 lattice queries,231944 walk commits,262144 stream states and65542 exact product pairs. Global binary64 event monotonicity and full hybrid error remain unproved.

Opt-in E1 refinement preserves depth0 exact output and fixed flow selection during localization. All30 original arms execute under the independently checked step bound:515070 total,512072 affine,2998 fallback,4532 shortened commits;413 sampled fallback RK4 checks, maximum difference4.555111846871185e-5 (diagnostic). d256 open p95 differences improve to0.596046/0.238419/0.238419/0.357628 microseconds (merge/diverge/mixed/reopening), but strict CDF10/30 and raw rank10/30 remain unchanged; quarter30/30 diagnostic, p9525pass/0fail/5undefined. More fallback steps occur with shorter durations; no monotone error, count reduction or final candidate-selection claim.

The complete195-line frozen K06 independent Python receipt auditor is now independent native Rust, including all153036 source cohorts with36 retained selected cohorts,234 exact decimal freight requests,1404 cargo equalities,64 oracle paths and944 captured Python threshold decisions. Six scalar/auto x1/2/4-worker outputs and Python dispatch have identical native bytes; fresh/frozen Python semantic parity. Exact four-lane products run38586 AVX2 batches; actual vpmuludq. A fresh independent review exposed missing top-level/phantom cargo claim validation; three real false acceptances and an initial hash-provenance repair failure are preserved, then corrected: all three mutations rejected while frozen valid receipt still accepted. Original registry hash is independently reconstructed from manifest path-order sums rather than copied from the target or older G06 totals.

Forty fresh processes, five repeats/mode: K06 Python median958.956ms/98752KiB vs native scalar1 74.533ms/19320KiB, auto1/2/4 74.553/84.097/78.648ms. No separately demonstrated SIMD or parallel full-process gain for this small audit. E1 oldB0w4 422.659ms/69532KiB vs refinedB4w1 714.022ms/58740KiB and B4w4 433.954ms/69900KiB; only same-candidate1-to4-worker speedup about1.65x, old/new trajectories differ. Headless236, control26, frontend18 plus2 subtests pass. Rust backend/Python display-dispatch remains; original Python is retained as an oracle and historical migration is not complete. Evidence artifacts/akm4_e1_fallback_native_20261201/C10_DISPOSITION.json and C09_REVIEW.md.

E1 PARTIAL, E8 original25750->25760 UNRESOLVED/not retried, E9 separately unauthorized: three outstanding existing IDs, two actionable. E0/E2-E7 scoped reference fulfillment and final common-model integration obligations remain. Original V03 0/9 full days,0/3 refinements; historical180,ACTIVE_CYCLE09, normative plans, source, thresholds,caps and original checkpoint unchanged. No automatic next cycle, manual full CI, main merge or release.
'''
ssot.write_text(ssot.read_text().rstrip()+section)
print('Prepared final disposition, SSOT continuation and pinned backup scripts; no scientific recomputation.')
