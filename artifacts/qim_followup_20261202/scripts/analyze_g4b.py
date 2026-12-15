#!/usr/bin/env python3
"""G4b: through-link bottleneck (cell 44, s:g10:22>g10:23|0) at 10 % or 50 % on [21600, 36000).

usage: analyze_g4b.py G4B_DIR T04_DIR OUT_JSON

A watched cell is "blocked" when the storage taken by its vehicles and by the holes still
travelling to its upstream end is within one truck footprint (12 m) of its storage, i.e. a
truck could not enter; for the spatial and point queues the holes term is zero. Receipts
written before the holes column existed (3 values per cell) fall back to the occupied length
alone, which under the kinematic-wave law detects a blocked link late; such rows are flagged.
Spillback onset is the first blocked time of a watched upstream cell; the effective spillback
speed is the distance of the farthest blocked cell over the time from onset to its blocking;
recovery is the first time after 36,000 s at which a blocked cell holds at most 20 % of its
storage in vehicles.
"""
import json
import os
import sys

G, T, OUT = sys.argv[1], sys.argv[2], sys.argv[3]


def load(d, n):
    p = os.path.join(d, n + '.json')
    return json.load(open(p)) if os.path.exists(p) else None


def wait(r):
    c = r['road_ledger_by_class'][0]
    return c[2] + c[3]


res = {}
for v in ['thru10', 'thru20', 'thru30', 'thru50']:
    for dt in ['10', '5', '2.5']:
        for law in ['sq', 'kw', 'pq']:
            r = load(G, f'valley_{v}_dt{dt}_{law}')
            b = load(T, f'valley_dt{dt}_{law}')
            if not (r and b):
                continue
            cells = r['watch']['cells']
            stride = r['watch'].get('per_cell', 3)
            rows = r['watch_series']
            t = [x[0] for x in rows]
            per = []
            for k, c in enumerate(cells):
                occ = [x[1 + stride * k] for x in rows]
                held = [x[1 + stride * k] + (x[4 + stride * k] if stride >= 4 else 0.0) for x in rows]
                full_occ = next((tt for tt, o in zip(t, occ) if o >= c['storage_m'] - 12.0 - 1e-6), None)
                blocked = next((tt for tt, o in zip(t, held) if o >= c['storage_m'] - 12.0 - 1e-6), None)
                rec = next((tt for tt, o in zip(t, occ) if tt > 36000 and o <= 0.2 * c['storage_m']), None) if blocked else None
                per.append({'cell': c['cell'], 'hops': c['hops'], 'distance_m': c['distance_m'], 'storage_m': c['storage_m'],
                            'peak_occupancy_m': max(occ), 'peak_held_m': max(held), 'first_full_occupied_s': full_occ,
                            'first_blocked_s': blocked, 'recovered_s': rec})
            up = [p for p in per if p['first_blocked_s'] is not None and p['hops'] > 0]
            onset = min((p['first_blocked_s'] for p in up), default=None)
            far = max(up, key=lambda p: (p['distance_m'], -p['first_blocked_s'])) if up else None
            speed = (far['distance_m'] / (far['first_blocked_s'] - onset)) if far and far['first_blocked_s'] > onset else None
            recs = [p['recovered_s'] for p in up if p['recovered_s'] is not None]
            sc = {d['time_s']: d.get('stuck_census', {}) for d in r['state_digests']}
            tt = r['car_travel_time_s']['outward_release_to_completion']
            res[f'{v}_dt{dt}_{law}'] = {
                'holes_column': stride >= 4,
                'completed': r['vehicles']['completed'], 'offered': r['vehicles']['offered'],
                'left_on_road_24h': r['vehicles']['on_road'], 'pending_24h': r['vehicles']['pending_entry'],
                'added_wait_veh_s': wait(r) - wait(b), 'outward_mean_s': [b['car_travel_time_s']['outward_release_to_completion']['mean'], tt['mean']],
                'outward_p95_s': tt['p95'], 'outward_max_s': tt['max'],
                'peak_on_road': r['max_atoms_on_road'], 'baseline_peak_on_road': b['max_atoms_on_road'],
                'cells_watched': len(cells) - 1, 'cells_blocked': len(up),
                'cells_full_occupied_only': len([p for p in per if p['first_full_occupied_s'] is not None and p['hops'] > 0]),
                'spillback_onset_s': onset,
                'farthest_blocked_distance_m': far['distance_m'] if far else 0.0,
                'farthest_blocked_s': far['first_blocked_s'] if far else None,
                'effective_spillback_speed_m_s': speed,
                'recovered_cells': [len(recs), len(up)],
                'recovery_last_s_after_removal': (max(recs) - 36000) if recs else None,
                'recovery_median_s_after_removal': (sorted(recs)[len(recs) // 2] - 36000) if recs else None,
                'stuck_census': {k: {x: s.get(x) for x in ['heads_waiting_physical', 'heads_waiting_reservation', 'physical_gridlock_cycles', 'cells_in_physical_cycles']} for k, s in sc.items()},
                'end_state_sha256': r['state_digests'][-1]['sha256'],
                'cells': per,
            }
json.dump(res, open(OUT, 'w'), indent=1)
for k, v in res.items():
    print(k, json.dumps({x: v[x] for x in ['holes_column', 'left_on_road_24h', 'added_wait_veh_s', 'outward_mean_s', 'outward_max_s', 'peak_on_road',
                                         'cells_blocked', 'cells_full_occupied_only', 'spillback_onset_s', 'farthest_blocked_distance_m',
                                         'farthest_blocked_s', 'effective_spillback_speed_m_s', 'recovered_cells',
                                         'recovery_median_s_after_removal', 'recovery_last_s_after_removal']}))
    print('   gridlock', {t: (s['physical_gridlock_cycles'], s['heads_waiting_physical']) for t, s in v['stuck_census'].items()})
