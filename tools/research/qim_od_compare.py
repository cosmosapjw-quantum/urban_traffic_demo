#!/usr/bin/env python3
"""Per-OD comparison of car trip times between two runs (trip tables), all ODs and affected ODs
(original route through cell 44): counts of better and worse ODs, trip-weighted changes, worst
increases. usage: od_braess.py EXP_DIR RUN_X RUN_Y OUT_JSON"""
import csv
import json
import math
import statistics
import sys

E, X, Y, OUT = sys.argv[1:5]


def load(n):
    od = {}
    for r in csv.DictReader(open(f'{E}/{n}.trips.csv')):
        if r['mode'] != '0' or r['complete'] == 'NaN':
            continue
        key = (int(r['first_cell']), int(r['last_cell']))
        od.setdefault(key, [[], False])
        od[key][0].append(float(r['complete']) - float(r['release']))
        od[key][1] |= bool(int(r['orig_mask']) & 1)
    return od


x, y = load(X), load(Y)
res = {}
for scope in ['all', 'affected', 'unaffected']:
    rows = []
    for k in set(x) & set(y):
        if scope == 'affected' and not x[k][1]:
            continue
        if scope == 'unaffected' and x[k][1]:
            continue
        mx, my = statistics.fmean(x[k][0]), statistics.fmean(y[k][0])
        rows.append((my - mx, len(y[k][0]), k, mx, my))
    worse = [r for r in rows if r[0] > 1e-9]
    better = [r for r in rows if r[0] < -1e-9]
    res[scope] = {'ods': len(rows), 'worse': len(worse), 'better': len(better), 'equal': len(rows) - len(worse) - len(better),
                  'trips_in_worse_ods': sum(r[1] for r in worse), 'trips_in_better_ods': sum(r[1] for r in better),
                  'trip_weighted_change_s': sum(r[0] * r[1] for r in rows) / max(sum(r[1] for r in rows), 1),
                  'worse_mean_increase_s': statistics.fmean([r[0] for r in worse]) if worse else 0.0,
                  'worse_p95_increase_s': sorted(r[0] for r in worse)[int(0.95 * (len(worse) - 1))] if worse else 0.0,
                  'worst': [{'od': list(r[2]), 'n': r[1], X: r[3], Y: r[4], 'change_s': r[0]} for r in sorted(worse, reverse=True)[:8]]}
json.dump(res, open(OUT, 'w'), indent=1)
for k, v in res.items():
    print(k, {a: (round(b, 2) if isinstance(b, float) else b) for a, b in v.items() if a != 'worst'})
    print('   worst', [(w['od'], w['n'], round(w['change_s'], 1)) for w in v['worst'][:5]])
