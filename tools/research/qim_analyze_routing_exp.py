#!/usr/bin/env python3
"""Bottleneck / bypass experiment analysis (stdlib only).

usage: analyze_exp.py EXP_DIR OUT_JSON

Runs (per dt): A, Adyn, B, C, C0, D, Dfixed (see lane_exp.sh). Watched cells in the trip tables
(bit order): 44 bottleneck, 50 arterial north of g10:23, 52 local east, 54 arterial west,
1586 bypass, 46 local east of g10:22, 48 local west of g10:22, 0 bridge.
"""
import json
import os
import sys
import subprocess
import shutil

E, OUT = sys.argv[1], sys.argv[2]
BITS = {'c44': 0, 'c50': 1, 'c52': 2, 'c54': 3, 'added_link': 4, 'c46': 5, 'c48': 6, 'bridge': 7, 'c42': 8, 'c1582': 9}
RUNS = ['A', 'Adyn', 'B', 'C', 'C0', 'D', 'Dfixed', 'A2fixed', 'A2dyn', 'D2fixed', 'D2', 'Ca30', 'Da30', 'D2a30', 'Aa30']


# Frontend only: the native backend produces all scientific summary fields.
native = os.environ.get('METROFLOW_QIM_TRIP_REPORT') or shutil.which('metroflow-qim-trip-report')
if not native:
    raise RuntimeError('metroflow-qim-trip-report required for routing-summary')
subprocess.run([native, 'routing-summary', E, OUT], check=True)
with open(OUT) as fp:
    res = json.load(fp)
for dt in ['5', '10']:
    for n in RUNS:
        v = res[f'dt{dt}'].get(n)
        if not v:
            continue
        q = v['queue'] or {}
        rc = v['route_choice'] or {}
        print(f'dt{dt} {n:6s} out {v["car_outward_s"]["mean"]:8.1f} p95 {v["car_outward_s"]["p95"]:8.1f} max {v["car_outward_s"]["max"]:8.1f}',
              f'delay {v["delay_total_veh_s"] / 3600:9.1f} veh-h', 'unfinished', v['unfinished']['on_road'], v['unfinished']['pending_entry'],
              'aff', None if not v.get('trip_time_affected') else round(v['trip_time_affected']['mean'], 1),
              'unaff', None if not v.get('trip_time_unaffected') else round(v['trip_time_unaffected']['mean'], 1),
              'sw', v.get('switched'), 'use', v.get('final_use'), 'q', q.get('cells_blocked_upstream'), q.get('onset_s'), q.get('recovery_last_after_36000_s'),
              'wall', v['wall_s'])
    print('ODCMP', res[f'dt{dt}'].get('od_compare_counts'))
print(json.dumps(res.get('cities'), indent=None)[:1500])
