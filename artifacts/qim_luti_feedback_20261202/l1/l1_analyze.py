#!/usr/bin/env python3
"""L1 analysis (independent of the engine audit): offer/entry order from the trip tables, T04 time-grid
comparison of the birth and offer admission laws. usage: l1_analyze.py L1_DIR OUT_JSON"""
import csv, json, os, sys
D, OUT = sys.argv[1], sys.argv[2]


def load(n):
    p = os.path.join(D, n + '.json')
    if not os.path.exists(p):
        return None
    r = json.load(open(p))
    tt = r['car_travel_time_s']
    cum, acc = [], 0.0
    for h in r['hourly']:
        acc += h['sinks']
        cum.append((h['hour'], acc))
    t = open(os.path.join(D, n + '.time')).read()
    wall = [l for l in t.splitlines() if 'Elapsed' in l][0].split()[-1]
    rss = int([l for l in t.splitlines() if 'Maximum resident' in l][0].split()[-1])
    out = {'identity': r['model_identity'], 'out_mean': tt['outward_release_to_completion']['mean'],
           'ret_mean': tt['return_release_to_completion']['mean'], 'road_mean': tt['road_offer_to_exit']['mean'],
           'out_p95': tt['outward_release_to_completion']['p95'], 'completed': r['vehicles']['completed'],
           'offered': r['vehicles']['offered'], 'cum_hourly': cum, 'audit': r['offer_entry_audit'],
           'end_sha': r['state_digests'][-1]['sha256'], 'wall': wall, 'rss_kib': rss}
    if 'product' in r and 'person_legs' in r['product']:
        out['person_legs'] = r['product']['person_legs']
    pr = r.get('persons')
    if pr:
        out['persons'] = pr
    mr = r.get('multimodal_realized')
    if mr:
        out['outward_by_mode'] = mr['outward_by_mode']
    return out


def trips(n):
    p = os.path.join(D, n + '.trips.csv')
    if not os.path.exists(p):
        return None
    early = lead_max = 0.0
    n_rows = n_ent = rel_after = 0
    with open(p) as f:
        for row in csv.DictReader(f):
            if row['mode'] != '0':
                continue
            n_rows += 1
            e, o, r = float(row['entered']), float(row['offered']), float(row['release'])
            if e == e:
                n_ent += 1
                if e < o - 1e-9:
                    early += 1
                    lead_max = max(lead_max, o - e)
            if r > o + 1e-9:
                rel_after += 1
    return {'car_rows': n_rows, 'with_entry': n_ent, 'entered_before_offer': early, 'max_lead_s': lead_max, 'release_after_offer': rel_after}


def curve_err(a, b, total):
    hb = dict(b['cum_hourly'])
    return max((abs(x - hb.get(h, 0.0)) for h, x in a['cum_hourly']), default=0.0) / total


res = {'criteria': 'T04: mean |m(dt) - m(dt/2)| <= max(1 s, 2 % of m(dt/2)); completion curve max hourly |C(dt)-C(dt/2)| <= 2 % of total demand',
       'runs': {}, 'trip_tables': {}, 't04': {}}
names = sorted(x[:-5] for x in os.listdir(D) if x.endswith('.json') and not x.startswith('RS_'))
for n in names:
    r = load(n)
    if r:
        res['runs'][n] = {k: v for k, v in r.items() if k != 'cum_hourly'}
        t = trips(n)
        if t:
            res['trip_tables'][n] = t
for kind in ['car', 'mm']:
    for law in ['birth', 'offer']:
        rr = {d: load(f'{kind}_{law}_dt{d}') for d in ['10', '5', '2.5']}
        if any(v is None for v in rr.values()):
            continue
        total = sum(rr['2.5']['offered'])
        rows = {}
        for a, b in [('10', '5'), ('5', '2.5')]:
            x, y = rr[a], rr[b]
            row = {}
            for m in ['out_mean', 'ret_mean', 'road_mean']:
                err = abs(x[m] - y[m])
                tol = max(1.0, 0.02 * y[m])
                row[m] = {'dt': x[m], 'ref': y[m], 'err': err, 'tol': tol, 'pass': err <= tol}
            ce = curve_err(x, y, total)
            row['completion_curve'] = {'err_share': ce, 'tol': 0.02, 'pass': ce <= 0.02}
            rows[f'{a}_vs_{b}'] = row
        res['t04'][f'{kind}_{law}'] = rows
json.dump(res, open(OUT, 'w'), indent=1)
for k, v in res['t04'].items():
    for p, row in v.items():
        print(k, p, {m: (round(row[m]['dt'], 2), round(row[m]['ref'], 2), round(row[m]['err'], 2), row[m]['pass']) for m in ['out_mean', 'road_mean']},
              round(row['completion_curve']['err_share'], 4), row['completion_curve']['pass'])
for n, t in res['trip_tables'].items():
    print(n, t)
