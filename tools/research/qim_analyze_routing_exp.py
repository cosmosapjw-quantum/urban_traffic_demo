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
import tempfile
import shutil

E, OUT = sys.argv[1], sys.argv[2]
BITS = {'c44': 0, 'c50': 1, 'c52': 2, 'c54': 3, 'added_link': 4, 'c46': 5, 'c48': 6, 'bridge': 7, 'c42': 8, 'c1582': 9}
RUNS = ['A', 'Adyn', 'B', 'C', 'C0', 'D', 'Dfixed', 'A2fixed', 'A2dyn', 'D2fixed', 'D2', 'Ca30', 'Da30', 'D2a30', 'Aa30']


def load(n):
    p = os.path.join(E, n + '.json')
    return json.load(open(p)) if os.path.exists(p) else None


def queue(r):
    if 'watch' not in r:
        return None
    cells = r['watch']['cells']
    stride = r['watch'].get('per_cell', 3)
    rows = r['watch_series']
    t = [x[0] for x in rows]
    per = []
    for k, cc in enumerate(cells):
        occ = [x[1 + stride * k] for x in rows]
        held = [x[1 + stride * k] + (x[4 + stride * k] if stride >= 4 else 0.0) for x in rows]
        blocked = next((tt for tt, o in zip(t, held) if o >= cc['storage_m'] - 12.0 - 1e-6), None)
        rec = next((tt for tt, o in zip(t, occ) if tt > 36000 and o <= 0.2 * cc['storage_m']), None) if blocked else None
        per.append({'cell': cc['cell'], 'hops': cc['hops'], 'distance_m': cc['distance_m'], 'first_blocked_s': blocked, 'recovered_s': rec,
                    'peak_atoms': max(x[2 + stride * k] for x in rows)})
    up = [p for p in per if p['first_blocked_s'] is not None and p['hops'] > 0]
    onset = min((p['first_blocked_s'] for p in up), default=None)
    far = max(up, key=lambda p: (p['distance_m'], -p['first_blocked_s'])) if up else None
    recs = [p['recovered_s'] for p in up if p['recovered_s'] is not None]
    head = per[0]
    return {'bottleneck_peak_atoms': head['peak_atoms'], 'cells_blocked_upstream': len(up), 'onset_s': onset,
            'farthest_blocked_m': far['distance_m'] if far else 0.0, 'recovered': [len(recs), len(up)],
            'recovery_last_after_36000_s': (max(recs) - 36000) if recs else None}


def summarize(n, base_entered=None, local=None):
    r = load(n)
    if r is None:
        return None
    led = r['road_ledger_by_class']
    names = ['car', 'freight', 'bus']
    delay = {names[k]: {'source_wait_veh_s': led[k][2], 'stop_line_wait_veh_s': led[k][3], 'per_vehicle_s': (led[k][2] + led[k][3]) / led[k][0] if led[k][0] else None}
             for k in range(len(led))}
    s = {
        'identity': r['model_identity'], 'run_spec': r['run_spec'], 'step_s': r['step_s'],
        'vehicles': r['vehicles'], 'persons': r['persons'], 'cargo_kg': r['cargo_kg'],
        'freight': {k: r['freight'].get(k) for k in ['consignments', 'consignments_delivered']},
        'unfinished': {'on_road': r['vehicles']['on_road'], 'pending_entry': r['vehicles']['pending_entry'],
                       'persons_not_completed': [a - b for a, b in zip(r['persons']['requested'], r['persons']['completed'])]},
        'car_outward_s': r['car_travel_time_s']['outward_release_to_completion'], 'car_return_s': r['car_travel_time_s']['return_release_to_completion'],
        'delay_by_class': delay, 'delay_total_veh_s': sum(x[2] + x[3] for x in led),
        'queue': queue(r), 'route_choice': r.get('route_choice'),
        'wall_s': r.get('wall_s'), 'peak_rss_bytes': r.get('peak_rss_bytes'), 'simulation_s': r['timing_s'].get('simulation'),
        'stuck_end': r['state_digests'][-1].get('stuck_census', {}).get('physical_gridlock_cycles'),
    }
    entered = r.get('cell_entered_end')
    if entered is not None:
        s['entries'] = {k: entered[c] if c < len(entered) else None for k, c in [('c44', 44), ('c50', 50), ('c52', 52), ('c54', 54), ('added_link', 1586), ('c46', 46), ('c48', 48), ('bridge', 0), ('bridge_g34', 2), ('c42', 42), ('c1582', 1582)]}
        if local is not None:
            s['entries_local_links'] = sum(e for c, e in enumerate(entered) if c < len(local) and local[c])
            s['entries_arterial_links'] = sum(e for c, e in enumerate(entered) if c < len(local) and not local[c])
        if base_entered is not None:
            n0 = min(len(base_entered), len(entered))
            diff = [(entered[c] - base_entered[c], c) for c in range(n0)]
            s['largest_entry_increase_vs_A'] = [(c, d) for d, c in sorted(diff, reverse=True)[:10]]
            s['largest_entry_decrease_vs_A'] = [(c, d) for d, c in sorted(diff)[:5]]
    if n in TRIP_STATS:
        s.update(TRIP_STATS[n])
    if n in OD_ACCESS:
        s['od_costs'] = OD_ACCESS[n]
    return s

# Native backend owns trip and OD aggregation. Match the historical input scope.
def native_reports(suffix, command):
    files = sorted(
        os.path.join(E, f'{n}_dt{dt}.{suffix}.csv')
        for dt in ('5', '10') for n in RUNS
        if os.path.isfile(os.path.join(E, f'{n}_dt{dt}.json'))
        and os.path.isfile(os.path.join(E, f'{n}_dt{dt}.{suffix}.csv'))
    )
    if not files:
        return {}
    native = os.environ.get('METROFLOW_QIM_TRIP_REPORT') or shutil.which('metroflow-qim-trip-report')
    if not native:
        raise RuntimeError('metroflow-qim-trip-report required for trip/OD computation')
    with tempfile.TemporaryDirectory() as temp:
        out = os.path.join(temp, command+'.json')
        subprocess.run([native, command, out, *files], check=True)
        with open(out) as fp:
            return json.load(fp)

OD_ACCESS = native_reports('od', 'od-access')
TRIP_STATS = native_reports('trips', 'routing-full')


res = {}
for dt in ['5', '10']:
    a = load(f'A_dt{dt}')
    base = a.get('cell_entered_end') if a else None
    local = None
    if a is not None:
        man = a.get('cell_is_route_origin')
    rows = {}
    for n in RUNS:
        x = summarize(f'{n}_dt{dt}', base)
        if x is not None:
            rows[n] = x
    # per-OD comparison of affected ODs between scenarios (same OD keys)
    if all(k in rows and '_od_means' in rows[k] for k in ('B', 'C', 'D', 'D2')):
        common = set(rows['B']['_od_means']) & set(rows['C']['_od_means']) & set(rows['D']['_od_means']) & set(rows['D2']['_od_means'])
        diffs = []
        for k in common:
            if any(rows[x]['_od_means'][k][1] is None for x in ('B','C','D','D2')):
                continue
            nB, mB = rows['B']['_od_means'][k]
            diffs.append((nB, k, mB, rows['C']['_od_means'][k][1], rows['D']['_od_means'][k][1], rows['D2']['_od_means'][k][1], rows.get('A', {}).get('_od_means', {}).get(k, (0, None))[1]))
        diffs.sort(reverse=True)
        rows['od_compare_top'] = [{'od': k, 'n': n_, 'A': mA, 'B': mB, 'C': mC, 'D': mD, 'D2': mD2} for n_, k, mB, mC, mD, mD2, mA in diffs[:15]]
        rows['od_compare_counts'] = {'ods': len(diffs), 'C_better_than_B': sum(1 for x in diffs if x[3] < x[2]),
                                     'D_better_than_C': sum(1 for x in diffs if x[4] < x[3] - 1e-9), 'D_worse_than_C': sum(1 for x in diffs if x[4] > x[3] + 1e-9),
                                     'D2_better_than_C': sum(1 for x in diffs if x[5] < x[3] - 1e-9), 'D2_worse_than_C': sum(1 for x in diffs if x[5] > x[3] + 1e-9)}
    for v in rows.values():
        if isinstance(v, dict):
            v.pop('_od_means', None)
    res[f'dt{dt}'] = rows
for c in ['river', 'coastal']:
    for lab in ['fix', 'dyn']:
        r = load(f'{c}_{lab}_dt5')
        if r:
            res.setdefault('cities', {})[f'{c}_{lab}_dt5'] = {'car_outward_s': r['car_travel_time_s']['outward_release_to_completion'],
                                                              'vehicles': r['vehicles'], 'route_choice': r.get('route_choice'), 'wall_s': r.get('wall_s'),
                                                              'peak_rss_bytes': r.get('peak_rss_bytes'), 'simulation_s': r['timing_s'].get('simulation'),
                                                              'delay_total_veh_s': sum(x[2] + x[3] for x in r['road_ledger_by_class'])}
json.dump(res, open(OUT, 'w'), indent=1)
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
