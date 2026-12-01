#!/usr/bin/env python3
"""Bottleneck / bypass experiment analysis (stdlib only).

usage: analyze_exp.py EXP_DIR OUT_JSON

Runs (per dt): A, Adyn, B, C, C0, D, Dfixed (see lane_exp.sh). Watched cells in the trip tables
(bit order): 44 bottleneck, 50 arterial north of g10:23, 52 local east, 54 arterial west,
1586 bypass, 46 local east of g10:22, 48 local west of g10:22, 0 bridge.
"""
import csv
import json
import math
import os
import statistics
import sys

E, OUT = sys.argv[1], sys.argv[2]
BITS = {'c44': 0, 'c50': 1, 'c52': 2, 'c54': 3, 'added_link': 4, 'c46': 5, 'c48': 6, 'bridge': 7, 'c42': 8, 'c1582': 9}
RUNS = ['A', 'Adyn', 'B', 'C', 'C0', 'D', 'Dfixed', 'A2fixed', 'A2dyn', 'D2fixed', 'D2', 'Ca30', 'Da30', 'D2a30', 'Aa30']


def load(n):
    p = os.path.join(E, n + '.json')
    return json.load(open(p)) if os.path.exists(p) else None


def trips(n):
    p = os.path.join(E, n + '.trips.csv')
    if not os.path.exists(p):
        return None
    out = []
    for r in csv.DictReader(open(p)):
        out.append({'id': int(r['id']), 'mode': int(r['mode']), 'o': int(r['first_cell']), 'd': int(r['last_cell']),
                    'dep': int(r['dep_switch']), 'enr': int(r['enroute_switches']), 'release': float(r['release']),
                    'complete': float(r['complete']) if r['complete'] != 'NaN' else math.nan,
                    'om': int(r['orig_mask']), 'fm': int(r['final_mask']), 'ofree': float(r['orig_free_s']), 'ffree': float(r['final_free_s'])})
    return out


def pct(xs, q):
    if not xs:
        return None
    xs = sorted(xs)
    k = (len(xs) - 1) * q
    f = math.floor(k)
    c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)


def dist(xs):
    xs = [x for x in xs if not math.isnan(x)]
    if not xs:
        return None
    return {'n': len(xs), 'mean': statistics.fmean(xs), 'p50': pct(xs, .5), 'p90': pct(xs, .9), 'p95': pct(xs, .95), 'max': max(xs)}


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
    tr = trips(n)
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
    if tr is not None:
        cars = [t for t in tr if t['mode'] == 0]
        aff = [t for t in cars if t['om'] & 1]
        un = [t for t in cars if not t['om'] & 1]
        tt = lambda ts: [t['complete'] - t['release'] for t in ts]
        s['trip_time_affected'] = dist(tt(aff))
        s['trip_time_unaffected'] = dist(tt(un))
        s['affected_trips'] = len(aff)
        s['switched'] = {'trips': sum(1 for t in cars if t['dep'] or t['enr']), 'departure': sum(1 for t in cars if t['dep']),
                         'en_route': sum(1 for t in cars if t['enr']), 'en_route_switches': sum(t['enr'] for t in cars),
                         'affected_switched': sum(1 for t in aff if t['dep'] or t['enr'])}
        s['final_use'] = {k: sum(1 for t in cars if t['fm'] >> b & 1) for k, b in BITS.items()}
        s['added_link_users_by_hour'] = [(h, n) for h, n in sorted({h: sum(1 for t in cars if t['fm'] >> 4 & 1 and int(t['release'] // 3600) == h) for h in range(24)}.items()) if n]
        ods = {}
        for t in aff:
            ods.setdefault((t['o'], t['d']), []).append(t['complete'] - t['release'])
        top = sorted(ods.items(), key=lambda kv: -len(kv[1]))[:15]
        s['top_affected_od'] = [{'od': list(k), 'n': len(v), 'mean_s': statistics.fmean(v), 'p95_s': pct(v, .95)} for k, v in top]
        s['_od_means'] = {f'{k[0]}>{k[1]}': (len(v), statistics.fmean(v)) for k, v in ods.items()}
    odp = os.path.join(E, n + '.od.csv')
    if os.path.exists(odp):
        by_t = {}
        with open(odp) as fh:
            rd = csv.reader(fh)
            next(rd)
            for x in rd:
                by_t.setdefault(float(x[0]), []).append((int(x[1]), int(x[2]), float(x[3]), float(x[4])))
        acc = {}
        for t, xs in sorted(by_t.items()):
            ratio = [c / f for o, d, c, f in xs if f > 0]
            within = {}
            for o, d, c, f in xs:
                within.setdefault(o, [0, 0])
                within[o][0] += c <= 900.
                within[o][1] += f <= 900.
            acc[str(int(t))] = {'od_pairs': len(xs), 'mean_cost_over_free': statistics.fmean(ratio) if ratio else None,
                                'p95_cost_over_free': pct(ratio, .95), 'max_cost_over_free': max(ratio) if ratio else None,
                                'mean_destinations_within_15min': statistics.fmean([v[0] for v in within.values()]),
                                'mean_destinations_within_15min_free': statistics.fmean([v[1] for v in within.values()])}
        s['od_costs'] = acc
    return s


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
    if all(k in rows for k in ('B', 'C', 'D', 'D2')):
        common = set(rows['B']['_od_means']) & set(rows['C']['_od_means']) & set(rows['D']['_od_means']) & set(rows['D2']['_od_means'])
        diffs = []
        for k in common:
            nB, mB = rows['B']['_od_means'][k]
            diffs.append((nB, k, mB, rows['C']['_od_means'][k][1], rows['D']['_od_means'][k][1], rows['D2']['_od_means'][k][1], rows['A']['_od_means'].get(k, (0, None))[1] if 'A' in rows else None))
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
