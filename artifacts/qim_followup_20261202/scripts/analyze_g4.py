#!/usr/bin/env python3
"""G4 Valley bottleneck analysis (stdlib only).

usage: analyze_g4.py T04_DIR OUT_JSON
Baseline: valley_dt10_<law>; bottleneck: valley_bn{allday,peak}_dt<dt>_<law> with the watch
series of the bottleneck cell (776) and its upstream cells (8 hops).
"""
import json
import os
import sys

D, OUT = sys.argv[1], sys.argv[2]


def load(n):
    p = os.path.join(D, n + '.json')
    return json.load(open(p)) if os.path.exists(p) else None


def ledger_wait(r):
    car = r['road_ledger_by_class'][0]
    return car[2] + car[3]  # source wait + node delay, veh s


res = {}
for law in ['sq', 'kw', 'pq']:
    base = load(f'valley_dt10_{law}')
    for v, dt in [('allday', '10'), ('peak', '10'), ('peak', '5')]:
        r = load(f'valley_bn{v}_dt{dt}_{law}')
        if not (r and base):
            continue
        w = r.get('watch', {})
        cells = w.get('cells', [])
        rows = r.get('watch_series', [])
        out = {'left_on_road_24h': r['vehicles']['on_road'], 'pending_24h': r['vehicles']['pending_entry'],
               'completed': r['vehicles']['completed'], 'offered': r['vehicles']['offered'],
               'added_wait_veh_s': ledger_wait(r) - ledger_wait(base),
               'outward_mean_s': [base['car_travel_time_s']['outward_release_to_completion']['mean'], r['car_travel_time_s']['outward_release_to_completion']['mean']],
               'outward_max_s': [base['car_travel_time_s']['outward_release_to_completion']['max'], r['car_travel_time_s']['outward_release_to_completion']['max']],
               'stuck_census_end': r['state_digests'][-1].get('stuck_census')}
        if rows and cells:
            t = [x[0] for x in rows]
            onset = {}
            for k, c in enumerate(cells):
                occ = [x[1 + 3 * k] for x in rows]
                full_at = next((tt for tt, o in zip(t, occ) if o >= c['storage_m'] - 5.0 - 1e-6), None)
                peak = max(occ)
                rec = None
                if v == 'peak' and full_at is not None:
                    rec = next((tt for tt, o in zip(t, occ) if tt > 36000 and o <= 0.2 * c['storage_m']), None)
                onset[c['cell']] = {'hops': c['hops'], 'distance_m': c['distance_m'], 'storage_m': c['storage_m'],
                                    'first_full_s': full_at, 'peak_occupancy_m': peak, 'recovered_s': rec}
            full = [x for x in onset.values() if x['first_full_s'] is not None and x['hops'] > 0]
            out['upstream_cells_watched'] = len(cells) - 1
            out['upstream_cells_ever_full'] = len(full)
            out['spillback_onset_s'] = min((x['first_full_s'] for x in full), default=None)
            by_hop = {}
            for x in full:
                by_hop.setdefault(x['hops'], []).append(x)
            out['first_full_by_hop'] = {h: min(y['first_full_s'] for y in xs) for h, xs in sorted(by_hop.items())}
            out['max_distance_full_m'] = max((x['distance_m'] + x.get('length', 0) for x in full), default=0.0)
            pts = sorted((x['distance_m'], x['first_full_s']) for x in full)
            if len(pts) >= 2 and pts[-1][1] > pts[0][1]:
                out['mean_spillback_speed_m_s'] = (pts[-1][0] - pts[0][0]) / (pts[-1][1] - pts[0][1])
            if v == 'peak':
                recs = [x['recovered_s'] for x in full if x['recovered_s'] is not None]
                out['recovery_last_cell_s_after_removal'] = (max(recs) - 36000) if recs else None
                out['recovered_cells'] = [len(recs), len(full)]
            bn = cells[0]['cell']
            out['bottleneck_cell'] = bn
            out['bottleneck_peak_atoms'] = max(x[2] for x in rows)
            out['bottleneck_peak_ready_atoms'] = max(x[3] for x in rows)
        res[f'{v}_dt{dt}_{law}'] = out
json.dump(res, open(OUT, 'w'), indent=1)
for k, v in res.items():
    print(k, json.dumps({x: v.get(x) for x in ['left_on_road_24h', 'pending_24h', 'added_wait_veh_s', 'outward_mean_s', 'outward_max_s',
                                              'spillback_onset_s', 'upstream_cells_ever_full', 'first_full_by_hop', 'mean_spillback_speed_m_s',
                                              'recovery_last_cell_s_after_removal', 'recovered_cells', 'bottleneck_peak_atoms']}))
    sc = v.get('stuck_census_end') or {}
    print('   stuck', {x: sc.get(x) for x in ['heads_waiting_physical', 'heads_waiting_reservation', 'physical_gridlock_cycles', 'cells_in_physical_cycles']})
