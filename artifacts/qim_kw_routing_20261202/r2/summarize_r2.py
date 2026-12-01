#!/usr/bin/env python3
"""R2 checks of dynamic route choice (stdlib only): observation-only equality with R1, determinism,
fresh-process restart, no future information (future50), announced closure, and the free-time
observation bias of the first build (r2a) against the repaired build (r2).
usage: summarize_r2.py RAW_DIR OUT_JSON"""
import json
import os
import sys

RAW, OUT = sys.argv[1], sys.argv[2]


def L(*p):
    return json.load(open(os.path.join(RAW, *p)))


def shas(r):
    return [d['sha256'] for d in r['state_digests']]


res = {}
obs, r1 = L('r2', 'valley_fixed_observe.json'), L('r1', 'valley_dt10_kw.json')
res['observation_only_equals_R1'] = shas(obs) == shas(r1)
a, b = L('r2', 'valley_dyn_a.json'), L('r2', 'valley_dyn_b.json')
res['dynamic_determinism_two_runs'] = shas(a) == shas(b)
z = L('r2', 'restart_dyn_resume.json')
res['dynamic_restart_end_equal'] = z['state_digests'][-1]['sha256'] == a['state_digests'][-1]['sha256']
res['dynamic_baseline_valley_dt10'] = {'route_choice': a['route_choice'], 'outward_mean_s': a['car_travel_time_s']['outward_release_to_completion']['mean'],
                                      'fixed_outward_mean_s': obs['car_travel_time_s']['outward_release_to_completion']['mean'], 'wall_s': a['wall_s'], 'fixed_wall_s': obs['wall_s']}
f, ref = L('exp_windows', 'future50_dyn.json'), L('exp_windows', 'thru10_dyn_ref.json')
res['no_future_information'] = {'window': 'factor 0.3 on cell 50 during [50000, 60000) s',
                                'digests': [{'t': x['time_s'], 'equal': x['sha256'] == y['sha256']} for x, y in zip(f['state_digests'], ref['state_digests'])]}
res['announced_bridge_closure_0700_1200'] = {}
for lab in ['fix', 'dyn']:
    r = L('exp_windows', f'closure_{lab}.json')
    res['announced_bridge_closure_0700_1200'][lab] = {'outward_s': r['car_travel_time_s']['outward_release_to_completion'], 'vehicles': r['vehicles'],
                                                     'route_choice': r.get('route_choice')}
old = L('r2a', 'valley_dyn_a.json')
res['free_time_bias_first_build_r2a'] = {
    'defect': 'observed delays measured against length / link speed (the original router free time) instead of the class free traversal (class speed 10 m/s caps arterial speeds 14-16 m/s): every arterial traversal looked delayed in free flow',
    'r2a_baseline_counters': old['route_choice']['counters'], 'r2a_wall_s': old['wall_s'],
    'r2_baseline_counters': a['route_choice']['counters'], 'r2_wall_s': a['wall_s']}
for lab, d in [('r2a', 'r2a'), ('r2', 'r2')]:
    for n in ['thru10_fixed', 'thru10_dyn']:
        r = L(d, f'{n}.json')
        res.setdefault('thru10_dt10', {})[f'{lab}_{n}'] = {'outward_s': r['car_travel_time_s']['outward_release_to_completion'],
                                                          'switched': (r.get('route_choice') or {}).get('trips_switched'), 'wall_s': r['wall_s']}
json.dump(res, open(OUT, 'w'), indent=1)
print(json.dumps({k: v for k, v in res.items() if k in ('observation_only_equals_R1', 'dynamic_determinism_two_runs', 'dynamic_restart_end_equal')}))
print(json.dumps(res['no_future_information']))
