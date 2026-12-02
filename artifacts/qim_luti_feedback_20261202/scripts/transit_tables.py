#!/usr/bin/env python3
"""Transit service tables from run reports (reporting only). usage: transit_tables.py OUT_JSON RUN_JSON..."""
import json, os, sys

OUT, RUNS = sys.argv[1], sys.argv[2:]


def row(p):
    r = json.load(open(p))
    mm = r['multimodal']
    tr = mm['by_mode']['transit']
    lines = mm['lines']
    pk = sum(l['passenger_km'] for l in lines)
    place = sum(l['runs_completed'] * l['capacity'] * l['length_m'] / 1000 for l in lines)
    q = lambda d, k: (d or {}).get(k)
    t = open(p[:-5] + '.time').read().splitlines()
    wall = [l for l in t if 'Elapsed' in l][0].split()[-1]
    rss = int([l for l in t if 'Maximum resident' in l][0].split()[-1]) / 1048576
    inp = r.get('run_spec', '')
    out = {
        'run': os.path.basename(p)[:-5], 'identity_tail': r['model_identity'][-60:],
        'transit_requested': tr['requested'], 'transit_completed': tr['completed'], 'completion': tr['completion_of_requested'],
        'wait_mean_s': q(tr.get('wait_s'), 'mean'), 'wait_p95_s': q(tr.get('wait_s'), 'p95'),
        'wait_incl_unfinished_mean_s': q(tr.get('wait_incl_unfinished_s'), 'mean'), 'wait_incl_unfinished_p95_s': q(tr.get('wait_incl_unfinished_s'), 'p95'),
        'door_to_door_mean_s': q(tr['door_to_door_s'], 'mean'), 'door_to_door_p95_s': q(tr['door_to_door_s'], 'p95'),
        'denied_boardings': mm['counters']['denied_boardings'], 'persons_denied': tr.get('persons_denied_at_least_once'),
        'stranded': tr['stranded'], 'stranded_after_last_run': sum(l.get('stranded_after_last_run', 0) for l in lines),
        'unreachable': tr['unreachable'], 'unfinished': tr['unfinished'],
        'planned_bus_km': sum(l.get('planned_bus_km', 0) for l in lines), 'actual_bus_km': sum(l.get('actual_bus_km', 0) for l in lines),
        'peak_active_runs': mm['peak_active_runs'], 'passenger_km': pk, 'load_factor': pk / place if place else 0.,
        'runs': mm['runs'], 'runs_completed': sum(l['runs_completed'] for l in lines),
        'late_last_stop_mean_s': (sum((l['late_at_last_stop_s'] or {}).get('mean', 0) * l['runs_completed'] for l in lines) / max(1, sum(l['runs_completed'] for l in lines))),
        'bus_legs_on_detour': mm.get('bus_legs_on_detour'), 'detour_legs_available': mm.get('detour_legs_available'),
        'persons_completed_all_modes': sum(r['persons']['completed']) if isinstance(r.get('persons', {}).get('completed'), list) else None,
        'car_outward_mean_s': r['car_travel_time_s']['outward_release_to_completion']['mean'],
        'wall': wall, 'rss_gib': rss,
    }
    pl = r.get('product', {}).get('person_legs')
    if pl:
        out['person_legs'] = pl
    return out


rows = [row(p) for p in RUNS if os.path.exists(p)]
json.dump(rows, open(OUT, 'w'), indent=1)
keys = ['transit_completed', 'wait_mean_s', 'wait_p95_s', 'door_to_door_mean_s', 'denied_boardings', 'stranded', 'stranded_after_last_run',
        'planned_bus_km', 'actual_bus_km', 'peak_active_runs', 'passenger_km', 'load_factor', 'bus_legs_on_detour']
for r in rows:
    print(r['run'], {k: (round(r[k], 1) if isinstance(r[k], float) else r[k]) for k in keys})
