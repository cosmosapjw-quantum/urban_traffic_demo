#!/usr/bin/env python3
"""R1 analysis (stdlib only).

1. v3-legacy regression: the v4 binary with holes=step;source=step;merge=index against the
   previous round's receipts (every statistic equal; identities, digests of the re-encoded
   state, wall times excluded).
2. Event-time sources (v4 default) against the step-end rule (v3): source wait and stop-line
   (queue) wait per car, step refinement 10/5/2.5 s, the T04 criteria of the V1 plan
   (underloaded mean |m(dt) - m(dt/2)| <= max(1 s, 2 %); completion curve <= 2 % of demand),
   per-link entries.
3. Through-link bottleneck (cell 44, factor 0.1 / 0.2 on [21600, 36000)) at 10/5/2.5/1.25 s:
   spillback onset, extent, speed, recovery, delay (blocked criterion of the previous round).
4. Restart equality (save at 30,000 s, fresh-process resume).

usage: analyze_r1.py R1_DIR OLD_T04_DIR OLD_G4C_DIR OUT_JSON
"""
import json
import os
import sys
import shutil
import subprocess
import tempfile
R1, T04, G4C, OUT = sys.argv[1:5]
native = os.getenv('METROFLOW_QIM_TRIP_REPORT') or shutil.which('metroflow-qim-trip-report')
if not native:
    raise RuntimeError('metroflow-qim-trip-report required for R1 summary')
with tempfile.TemporaryDirectory() as td:
    out = os.path.join(td, 'r1.json')
    subprocess.run([native, 'r1-summary', R1, T04, G4C, out], check=True)
    with open(out) as fp:
        res = json.load(fp)
json.dump(res, open(OUT, 'w'), indent=1)
for c, v in res['legacy_regression'].items():
    print('LEGACY', c, v['equal'], v['n_differences'], v['differences'][:5])
for c, cr in res['event_sources'].items():
    for lab in ['v3', 'v4']:
        if lab not in cr:
            continue
        o = cr[lab]['observables']
        t = cr[lab]['T04']
        print(c, lab, 'out %.2f/%.2f/%.2f' % (o['out_mean']['dt10'], o['out_mean']['dt5'], o['out_mean']['dt2.5']),
              'srcwait %.2f/%.2f/%.2f' % (o['source_wait_per_car_s']['dt10'], o['source_wait_per_car_s']['dt5'], o['source_wait_per_car_s']['dt2.5']),
              'stopwait %.2f/%.2f/%.2f' % (o['stop_line_wait_per_car_s']['dt10'], o['stop_line_wait_per_car_s']['dt5'], o['stop_line_wait_per_car_s']['dt2.5']),
              '| T04 10v5', t['10_vs_5']['outward_pass'], round(t['10_vs_5']['outward_mean_abs_err_s'], 2),
              '5v2.5', t['5_vs_2.5']['outward_pass'], round(t['5_vs_2.5']['outward_mean_abs_err_s'], 2),
              'curve %.4f/%.4f' % (t['10_vs_5']['completion_curve_err_frac'], t['5_vs_2.5']['completion_curve_err_frac']),
              'links', t['10_vs_2.5']['link_entries_noon'], 'left', cr[lab]['left_on_road'])
for k, v in res['bottleneck'].items():
    print('BN', k, json.dumps({x: v[x] for x in ['left_on_road_24h', 'added_wait_veh_s', 'outward_mean_s', 'outward_max_s', 'cells_blocked',
                                                'spillback_onset_s', 'farthest_blocked_distance_m', 'effective_spillback_speed_m_s',
                                                'recovered_cells', 'recovery_last_s_after_removal', 'stuck_end']}))
print('RESTART', json.dumps(res['restart'])[:400])
