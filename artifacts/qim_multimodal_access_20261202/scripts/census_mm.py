#!/usr/bin/env python3
"""Census of the demand the car-only QIM model does not carry, from a multimodal run's person-trip
table (outward trips; every outward person-leg implies one return person-leg of the same mode).
Classified by mode, purpose, release hour band, origin/destination bank (connected component of
the legal walking graph) and crow-fly door distance. Analysis only.
usage: census_mm.py MM_INPUT.json TRIPS.csv OUT.json"""
import csv, json, math, sys, collections

inp = json.load(open(sys.argv[1]))
n = len(inp['nodes'])
par = list(range(n))
def f(x):
    while par[x] != x:
        par[x] = par[par[x]]
        x = par[x]
    return x
for a, b, _, _ in inp['walk']:
    par[f(a)] = f(b)
door = {b: d for b, d in inp['doors']}
comp_size = collections.Counter(f(i) for i in range(n))
big = [c for c, _ in comp_size.most_common()]
bank = {b: big.index(f(d)) for b, d in door.items()}
xy = inp['xy']
def crow(a, b):
    p, q = xy[door[a]], xy[door[b]]
    return math.hypot(p[0] - q[0], p[1] - q[1])
bands = [(0, 25200, 'before 07'), (25200, 32400, '07-09'), (32400, 39600, '09-11'), (39600, 54000, '11-15'), (54000, 61200, '15-17'), (61200, 72000, '17-20'), (72000, 1e9, 'after 20')]
def band(t):
    for a, b, k in bands:
        if a <= t < b:
            return k
rows = [r for r in csv.DictReader(open(sys.argv[2])) if r['parent'] == '-1']
out = {'outward_person_legs': len(rows), 'note': 'each outward person-leg implies one return person-leg of the same mode (requested = 2 x outward)'}
for key in ['mode', 'purpose']:
    out[f'by_{key}'] = dict(collections.Counter(r[key] for r in rows))
out['by_mode_purpose'] = {f'{k[0]}|{k[1]}': v for k, v in sorted(collections.Counter((r['mode'], r['purpose']) for r in rows).items())}
out['by_mode_release_band'] = {f'{k[0]}|{k[1]}': v for k, v in sorted(collections.Counter((r['mode'], band(float(r['release']))) for r in rows).items())}
def cross(r):
    if r['origin'] not in bank or r['destination'] not in bank:
        return 'no door'
    return 'same bank' if bank[r['origin']] == bank[r['destination']] else 'crosses river'
out['by_mode_bank'] = {f'{k[0]}|{k[1]}': v for k, v in sorted(collections.Counter((r['mode'], cross(r)) for r in rows).items())}
dist = collections.defaultdict(list)
for r in rows:
    if r['origin'] in door and r['destination'] in door:
        dist[r['mode']].append(crow(r['origin'], r['destination']))
out['crow_m_by_mode'] = {m: {'n': len(v), 'mean': sum(v) / len(v), 'p50': sorted(v)[len(v) // 2], 'max': max(v)} for m, v in dist.items()}
orig = collections.Counter((r['mode'], r['origin']) for r in rows)
dest = collections.Counter((r['mode'], r['destination']) for r in rows)
out['top_origins'] = {m: [(b, c) for (mm, b), c in orig.most_common() if mm == m][:5] for m in ['transit', 'walk', 'bike']}
out['top_destinations'] = {m: [(b, c) for (mm, b), c in dest.most_common() if mm == m][:5] for m in ['transit', 'walk', 'bike']}
out['walk_graph_components'] = [comp_size[c] for c in big[:4]]
json.dump(out, open(sys.argv[3], 'w'), indent=1)
print(json.dumps({k: out[k] for k in ['outward_person_legs', 'by_mode', 'by_purpose', 'by_mode_bank', 'crow_m_by_mode']}, indent=None))
