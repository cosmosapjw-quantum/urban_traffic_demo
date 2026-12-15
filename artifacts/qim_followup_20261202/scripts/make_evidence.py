#!/usr/bin/env python3
"""Copy the follow-up evidence (scripts, summaries, derivations, logs) into the worktree's
artifacts/qim_followup_20261202 and write the machine-readable evidence manifest."""
import hashlib
import json
import os
import shutil

RAW = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202'
WT = '/home/cosmosapjw/metroflow_qim_followup_20261202'
EV = WT + '/artifacts/qim_followup_20261202'

SCRIPTS = ['run_qim.sh', 'batch_city.sh', 'build_and_test.sh', 'check_reference.sh', 'verify_f3.sh', 'restart_check.sh',
           'restart_g2.sh', 'lanes_t04.sh', 'lane_g4b.sh', 'lane_g1.sh', 'lane_g4c.sh', 'lane_g4d.sh', 'lane_g4e.sh',
           'make_step_manifests.py', 'make_bottleneck_manifests.py', 'analyze_city.py', 'analyze_t04.py', 'analyze_g4.py',
           'analyze_g4b.py', 'make_evidence.py']
SUMMARIES = {
    't04_summary.json': 't04_summary.json', 'g1_summary.json': 'g1_summary.json', 'g2_summary.json': 'g2_summary.json',
    'g4_partial.json': 'g4_existing_bottleneck.json', 'g4b_summary.json': 'g4b_summary_occupied_only_FLAGGED.json',
    'g4c_summary.json': 'g4c_through_link_bottleneck.json', 'g7_summary.json': 'g7_integerization.json',
    'g3/g3_followup.json': 'g3_fluid_lineage_diagnostic.json', 'xm/CROSS_MACHINE_F3.json': 'cross_machine_f3.json',
    'xm/sandbox_valley_dt10.json': 'cross_machine_sandbox_receipt_digests.json', 'f3/g5_report.json': 'g5_reference_report.json',
    'f3/ring_search_3000.json': 'g0_ring_search_3000_f3.json', 'g0/ring_search_3000.json': 'g0_ring_search_3000_f2.json',
}
LOGS = {
    'ref_f4/reference_v2_sq.log': 'reference_v2_sq.log', 'ref_f4/reference_whole_sq.log': 'reference_whole_sq.log',
    'ref_f4/reference_whole_kw.log': 'reference_whole_kw.log', 'ref_f4/reference_whole_pq.log': 'reference_whole_pq.log',
    'ref_f4/legacy_regression.log': 'legacy_regression.log', 'ref_f4/head': 'reference_head.txt', 'ref_f4/diffstat': 'reference_diffstat.txt',
    'ref_f4/unit.log': 'unit_ref_f4.log', 'logs/f4_unit.log': 'unit_f4_final.log', 'f3/unit.log': 'unit_f3.log',
    'f3/binary.sha256': 'binary_f3.sha256', 'g4c/binary.sha256': 'binary_f4.sha256',
}
MANIFESTS = ['manifests/DERIVATION.json', 'manifests/BOTTLENECK_DERIVATION.json', 'manifests/BOTTLENECK_THROUGH_DERIVATION.json']


def sha(p):
    return hashlib.sha256(open(p, 'rb').read()).hexdigest()


files = {}
for sub, items in [('scripts', {s: s for s in SCRIPTS}), ('summaries', SUMMARIES), ('logs', LOGS),
                   ('manifests', {m: os.path.basename(m) for m in MANIFESTS})]:
    os.makedirs(f'{EV}/{sub}', exist_ok=True)
    for src, dst in items.items():
        p = f'{RAW}/{src}'
        if not os.path.exists(p):
            raise SystemExit(f'missing {p}')
        shutil.copyfile(p, f'{EV}/{sub}/{dst}')
        files[f'{sub}/{dst}'] = {'source': src, 'sha256': sha(p), 'bytes': os.path.getsize(p)}
shutil.copyfile(f'{WT}/artifacts/qim_audit_20261201/scripts/g3_compare.py', f'{EV}/scripts/g3_compare.py')
files['scripts/g3_compare.py'] = {'source': 'artifacts/qim_audit_20261201/scripts/g3_compare.py', 'sha256': sha(f'{EV}/scripts/g3_compare.py')}

C = lambda cid, claim, status, ev, section: {'id': cid, 'claim': claim, 'status': status, 'evidence': ev, 'report_section': section}
claims = [
    C('F01', 'Original V03 exact lane frozen: not run, checkpoints not opened, 0/9 days and 0/3 refinements unchanged.', 'established', [], 'A'),
    C('F02', 'Errata: audit manifest primary identity is qim-road-v2 (C4), not v1; C6 cross-machine equality covered only qim-road-v0, Valley, 43,200/86,400 s.', 'established', ['docs/research/qim_followup_20261202/ERRATA_QIM_AUDIT_20261201.json'], 'A'),
    C('F03', 'Whole-footprint admission has no reservation deadlock (proposition B.1); every permanent stop is a physical gridlock cycle.', 'derived', [], 'B.2'),
    C('F04', 'Ring search, 3,000 seeds (2,996 with demand): legacy v2 reservation deadlocks 349 (SQ) / 382 (KW); whole-footprint 0 / 0.', 'numerically checked', ['summaries/g0_ring_search_3000_f3.json', 'summaries/g0_ring_search_3000_f2.json'], 'B.3'),
    C('F05', 'Passage convention replaces the server convention; mean outward time falls by 22.0 / 24.9 / 22.7 s (3.2-3.5 %).', 'implementation-verified; literature-supported', ['summaries/t04_summary.json'], 'C.1'),
    C('F06', 'Python reference replays all crossing events of 48 cases bitwise for SQ, KW, PQ and the legacy rule; legacy reproduces the 32 audit cases.', 'implementation-verified', ['logs/reference_whole_sq.log', 'logs/reference_whole_kw.log', 'logs/reference_whole_pq.log', 'logs/reference_v2_sq.log', 'logs/legacy_regression.log'], 'C.2'),
    C('F07', 'G5: KW meets LWR onset, congested load and recovery front within declared tolerances at dt 10/5/2.5, cuts 0.5/0.1, w 5/2.5; SQ meets its derived prediction in 5 of 6 configurations; PQ no spillback; merge, diverge, free traversal, finite storage pass.', 'numerically checked', ['summaries/g5_reference_report.json'], 'C.3'),
    C('F08', 'G7: consignments separated from trucks; 20/50/44 trucks against 464/1,112/954; all consignments delivered; mass conserved.', 'implementation-verified (run level)', ['summaries/t04_summary.json'], 'D.1'),
    C('F09', 'Systematic sampling: contiguous blocks within one vehicle, r runs within r vehicles (proposition D.1); 0 bound violations; 1,743 of 1,744 links with F >= 100 within 2 + 3 sqrt F.', 'derived; numerically checked', ['summaries/g7_integerization.json'], 'D.2'),
    C('F10', 'T04 passes at dt 10 vs 5 and 5 vs 2.5 in all cities and laws; first order; dt 10 is 2.2-2.4 % above the Richardson limit, dt 5 about 1.1 %.', 'numerically checked', ['summaries/t04_summary.json'], 'E.1'),
    C('F11', 'Integer against fluid demand (replica m = 1, 2, 4): means within 0.2 %, minute peak on road 4-8 %.', 'numerically checked', ['summaries/t04_summary.json'], 'E.3'),
    C('F12', 'G3 diagnostic: QIM-KW holds 27.8 % (max 43.8 %) fewer vehicles than the fluid-lineage receipts; the bulk law with integer atoms locks (15,937 of 57,096 car trips).', 'numerically checked', ['summaries/g3_fluid_lineage_diagnostic.json'], 'E.4'),
    C('F13', 'G6: at moderate through-link cuts KW spills back earlier than SQ (100-1,730 s), adds 4.7-6.5 % delay and recovers later; at the 10 % cut onsets coincide; PQ 57-65 % less delay and no spillback.', 'numerically checked', ['summaries/g4c_through_link_bottleneck.json'], 'F.2'),
    C('F14', 'K12 head-to-head on modified geometry blocked by input pins and missing capacity-window input; baseline comparison on common support only.', 'blocked', ['crates/metroflow-headless/src/bin/metroflow-akm3-k12.rs'], 'F.3'),
    C('F15', 'Selected link law: QIM-KW (w = 5 m/s); SQ reference; PQ rejected for congested use; K12 link law consumed, model not selected.', 'decision', [], 'F.5'),
    C('F16', 'G4 existing bottleneck: +2.19e6 veh s, longest trip 4,938 s, no spillback (route-origin link); bypass blocked by fixed routes.', 'numerically checked; bypass blocked', ['summaries/g4_existing_bottleneck.json'], 'G'),
    C('F17', 'G1: KW dt 10 three repeats per city equal digests; wall <= 76.2 s, RSS <= 2.46 GiB under AS 8 GiB.', 'implementation-verified', ['summaries/g1_summary.json'], 'H.1'),
    C('F18', 'G2: six save/resume cases under active congestion equal the uninterrupted run at 86,400 s.', 'implementation-verified', ['summaries/g2_summary.json'], 'H.2'),
    C('F19', 'Cross-machine: commit e7ac5543, Valley dt 10, SQ and KW, 8 of 8 digests equal between workstation and sandbox; F4 diagnostics reproduce F3 digests (35 of 35).', 'implementation-verified', ['summaries/cross_machine_f3.json', 'summaries/cross_machine_sandbox_receipt_digests.json'], 'H.3'),
    C('F20', 'Product: vehicle trips complete; 60.0-60.1 % of requested person-legs supported; bus runs operate nearly empty; QIM is not MetroFlow complete.', 'numerically checked', ['summaries/t04_summary.json'], 'I'),
    C('F21', 'E1 remains PARTIAL; QIM free traversal is the single-vehicle finite-response law; interacting ordered law not used or settled.', 'derived', [], 'J'),
]
manifest = {
    'schema': 'metroflow_qim_followup_evidence_v1',
    'branch': 'research/qim-g0g8-followup-20261202',
    'base': '933c5b67',
    'commits': {'F1': '28c448c5', 'F2': '7b2b1797', 'F3': 'e7ac5543', 'F4': 'this commit (diagnostics, report, evidence)'},
    'model_identity_selected': 'qim-engine-v1+qim-road-v3+kinematic-wave-holes-finite-response+whole-footprint+w5',
    'report': 'docs/research/QIM_FOLLOWUP_G0G8_20261202.md',
    'raw_directory': RAW,
    'backup_directory': '/home/cosmosapjw/research_backups/metroflow_qim_followup_20261202',
    'approval_scope': 'research only; no main merge, release or E9 decision',
    'claims': claims,
    'files': files,
}
json.dump(manifest, open(f'{EV}/EVIDENCE_MANIFEST_FOLLOWUP.json', 'w'), indent=1)
print(json.dumps({'files': len(files) + 1, 'claims': len(claims), 'bytes': sum(v.get('bytes', 0) for v in files.values())}))
