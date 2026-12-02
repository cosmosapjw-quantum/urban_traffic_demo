#!/usr/bin/env python3
"""L3: source waits (entry - offer) by vehicle mode and origin cell, node-first vs weighted (reporting).
usage: l3_analyze.py L3_DIR OUT_JSON"""
import csv, json, os, sys
D, OUT = sys.argv[1], sys.argv[2]


def q(x, p):
    return x[min(len(x) - 1, int(round(p * (len(x) - 1))))] if x else None


res = {}
for f in sorted(os.listdir(D)):
    if not f.endswith('.trips.csv'):
        continue
    name = f[:-10]
    rep = json.load(open(os.path.join(D, name + '.json')))
    by = {}
    cells = {}
    with open(os.path.join(D, f)) as fh:
        for r in csv.DictReader(fh):
            e, o = float(r['entered']), float(r['offered'])
            if e != e or o != o:
                continue
            w = e - o
            by.setdefault(r['mode'], []).append(w)
            if r['mode'] == '0':
                c = cells.setdefault(r['first_cell'], [0, 0.0, 0.0])
                c[0] += 1
                c[1] += w
                c[2] = max(c[2], w)
    row = {}
    for m, ws in sorted(by.items()):
        ws.sort()
        row[{'0': 'car', '1': 'freight', '2': 'bus_leg'}.get(m, m)] = {'n': len(ws), 'mean_s': sum(ws) / len(ws), 'p95_s': q(ws, 0.95), 'max_s': ws[-1],
                                                                        'over_600_s': sum(1 for w in ws if w > 600)}
    cm = sorted(((v[1] / v[0], k, v[0], v[2]) for k, v in cells.items()), reverse=True)
    row['car_origin_cells'] = {'cells': len(cm), 'cells_mean_over_60_s': sum(1 for x in cm if x[0] > 60), 'worst5': [[k, round(m, 1), n, round(mx, 1)] for m, k, n, mx in cm[:5]]}
    mm = rep['multimodal']['by_mode']['transit']
    row['outcomes'] = {'transit_completed': mm['completed'], 'transit_d2d_mean_s': (mm['door_to_door_s'] or {}).get('mean'),
                       'car_outward_mean_s': rep['car_travel_time_s']['outward_release_to_completion']['mean'],
                       'car_road_mean_s': rep['car_travel_time_s']['road_offer_to_exit']['mean'],
                       'person_legs_completed': rep['product']['person_legs'].get('completed') if 'product' in rep else None,
                       'identity_tail': rep['model_identity'][-80:]}
    t = open(os.path.join(D, name + '.time')).read().splitlines()
    row['wall'] = [l for l in t if 'Elapsed' in l][0].split()[-1]
    res[name] = row
json.dump(res, open(OUT, 'w'), indent=1)
for k, v in res.items():
    print(k, {m: (v[m]['n'], round(v[m]['mean_s'], 1), round(v[m]['p95_s'], 1), round(v[m]['max_s'], 1), v[m]['over_600_s']) for m in ('car', 'freight', 'bus_leg') if m in v},
          v['car_origin_cells']['cells_mean_over_60_s'], v['outcomes']['transit_completed'], round(v['outcomes']['transit_d2d_mean_s'] or 0, 1),
          round(v['outcomes']['car_outward_mean_s'], 1), v['wall'])
