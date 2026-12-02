#!/usr/bin/env python3
"""Per-epoch records of LUTI campaigns (reporting only; every quantity comes from the Rust outputs).
usage: luti_analyze.py LUTI_DIR OUT_JSON CAMPAIGN [CAMPAIGN ...]"""
import json, os, sys

D, OUT, NAMES = sys.argv[1], sys.argv[2], sys.argv[3:]


def jl(p):
    return json.load(open(p)) if os.path.exists(p) else None


def timef(p):
    if not os.path.exists(p):
        return None, None
    t = open(p).read().splitlines()
    w = [l for l in t if 'Elapsed' in l][0].split()[-1]
    parts = [float(x) for x in w.split(':')]
    sec = parts[-1] + 60 * parts[-2] + (3600 * parts[-3] if len(parts) > 2 else 0)
    rss = int([l for l in t if 'Maximum resident' in l][0].split()[-1]) / 1048576
    return sec, rss


def epoch_row(d, n):
    day = jl(f'{d}/day_{n}.json')
    acc = jl(f'{d}/access_{n}.json')
    st = jl(f'{d}/state_{n}.json')
    summ = jl(f'{d}/summary_{n}.json') if n > 0 else None
    if not day or not acc or not st:
        return None
    full = acc['full']
    rows = [r for r in full['rows'] if not r.get('no_observation')]
    res = sum(r['residents'] for r in rows)
    wmean = lambda k, i=None: sum(r['residents'] * (r[k][i] if i is not None else r[k]) for r in rows) / max(res, 1)
    snap = [s for s in acc['snapshots'] if abs(s['t'] - 28800) < 1e-6][0]
    mm = day['multimodal']
    tr = mm['by_mode']['transit']
    hours = full['requests_by_release_hour']
    tot_h = [sum(hours[m][h] for m in hours) for h in range(24)]
    sec, rss = timef(f'{d}/day_{n}.time')
    ssec, srss = timef(f'{d}/step_{n + 1}.time')
    stocks = st['stocks']
    lines = mm['lines']
    pass_km = sum(l['passenger_km'] for l in lines)
    place_km = sum(l['runs_completed'] * l['capacity'] * l['length_m'] / 1000 for l in lines)
    row = {
        'epoch': n, 'service': (st.get('services') or [st['config']['service']])[min(n, len(st.get('services') or [1]) - 1)] if st.get('services') else st['config']['service'],
        'population': sum(s['original'] + s['inmigrants'] for s in stocks),
        'persistent_residents': sum(s['original'] for s in stocks), 'inmigrants_placed': sum(s['inmigrants'] for s in stocks),
        'pending_inmigrants': st['pending'], 'housing_capacity': sum(s['base_capacity'] + s['added'] for s in stocks),
        'added_capacity_total': sum(s['added'] for s in stocks),
        'occupancy': sum(s['original'] + s['inmigrants'] for s in stocks) / max(1, sum(s['base_capacity'] + s['added'] for s in stocks)),
        'jobs': full['total_opportunities'],
        'requested_outward': full['totals']['requested'], 'completed_outward': full['totals']['completed'],
        'unreachable_outward': full['totals']['unreachable'], 'unfinished_outward': full['totals']['unfinished'],
        'unsupported_outward': full['totals']['unsupported'],
        'person_legs': day['product']['person_legs'] if 'product' in day else None,
        'requests_peak_hour_share': max(tot_h) / max(1, sum(tot_h)), 'requests_by_hour': tot_h,
        'outward_by_mode': day['multimodal_realized']['outward_by_mode'],
        'car_outward_mean_s': day['car_travel_time_s']['outward_release_to_completion']['mean'],
        'car_road_mean_s': day['car_travel_time_s']['road_offer_to_exit']['mean'],
        'expected_composite_city': snap['resident_weighted_mean']['composite'],
        'realized_completion_probability': wmean('completion_probability'), 'realized_p1800': wmean('budget_probability', 0),
        'realized_impedance_jobs': wmean('impedance_mean') * full['total_opportunities'],
        'transit': {'requested': tr['requested'], 'completed': tr['completed'], 'stranded': tr['stranded'], 'unreachable': tr['unreachable'],
                    'wait_s': tr.get('wait_s'), 'door_to_door_s': tr['door_to_door_s'], 'denied': mm['counters']['denied_boardings'],
                    'passenger_km': pass_km, 'load_factor': pass_km / place_km if place_km else 0., 'peak_active_runs': mm['peak_active_runs']},
        'road': {k: day.get(k) for k in ['vehicles']}, 'source_wait_total_veh_s': day.get('road_totals', [0] * 7)[4] if day.get('road_totals') else None,
        'peak_on_road': max(r[1] for r in day['series_per_minute']) if day.get('series_per_minute') else None,
        'day_wall_s': sec, 'day_rss_gib': rss, 'step_wall_s': ssec, 'step_rss_gib': srss,
    }
    if summ:
        row['growth_in'] = {k: summ[k] for k in ['placed', 'pending', 'projects', 'added_capacity', 'eligible_blocks', 'offered']}
    nxt = jl(f'{d}/summary_{n + 1}.json')
    if nxt:
        dec = nxt['decisions']
        tot = sum(x['placed'] for x in dec)
        row['decision_next'] = {'placed': nxt['placed'], 'pending': nxt['pending'], 'projects': nxt['projects'], 'eligible_blocks': nxt['eligible_blocks'],
                                'blocks_receiving': len([x for x in dec if x['placed'] > 0]),
                                'herfindahl': sum((x['placed'] / tot) ** 2 for x in dec) if tot else 0.,
                                'top_blocks': sorted([[x['block'], x['placed'], x['added_capacity']] for x in dec], key=lambda r: -r[1])[:10],
                                'next_service': nxt.get('next_service'), 'transit_plan': (nxt.get('transit_plan') or {}).get('chains')}
    return row


def residents(d, n):
    st = jl(f'{d}/state_{n}.json')
    return {s['id']: s['original'] + s['inmigrants'] for s in st['stocks']} if st else None


out = {'campaigns': {}}
for name in NAMES:
    d = os.path.join(D, name)
    eps = []
    n = 0
    while os.path.exists(f'{d}/state_{n}.json'):
        r = epoch_row(d, n)
        if r:
            eps.append(r)
        n += 1
    cfg = jl(f'{d}/state_0.json')['config'] if os.path.exists(f'{d}/state_0.json') else None
    out['campaigns'][name] = {'config': cfg, 'epochs': eps, 'complete': os.path.exists(f'{d}/done')}
# Twin distances: residents placed differently (half the L1 distance of the block residents).
pairs = [(a, a + '_birth') for a in NAMES if a + '_birth' in NAMES]
out['twins'] = {}
for a, b in pairs:
    rows = []
    for n in range(0, 10):
        ra, rb = residents(os.path.join(D, a), n), residents(os.path.join(D, b), n)
        if not ra or not rb:
            break
        rows.append({'epoch': n, 'residents_moved': sum(abs(ra[k] - rb[k]) for k in ra) / 2, 'blocks_differing': sum(1 for k in ra if ra[k] != rb[k])})
    out['twins'][a] = rows
json.dump(out, open(OUT, 'w'), indent=1)
for name, c in out['campaigns'].items():
    for e in c['epochs']:
        g = e.get('decision_next') or {}
        print(name, e['epoch'], e['population'], e['pending_inmigrants'], round(e['realized_p1800'], 4), round(e['realized_completion_probability'], 4),
              round(e['car_outward_mean_s'], 1), e['transit']['completed'], g.get('placed'), g.get('projects'), g.get('blocks_receiving'),
              round(g.get('herfindahl', 0), 3), e['day_wall_s'], round(e['day_rss_gib'] or 0, 2))
for a, rows in out['twins'].items():
    print('twin', a, [(r['epoch'], r['residents_moved'], r['blocks_differing']) for r in rows])
