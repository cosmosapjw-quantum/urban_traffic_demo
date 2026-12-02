#!/usr/bin/env python3
"""Is the day-to-day drop of the project blocks' realized impedance a growth effect or a selection
(regression-to-the-mean) effect? Across blocks with requests on both days, fit
d = imp_{n+1} - imp_n on imp_n over blocks WITHOUT in-migrants placed at step n (ordinary least
squares), then report the mean residual of the project blocks and of the vacancy-filled blocks.
usage: feedback_control.py LUTI_DIR CAMPAIGN..."""
import json, sys

D, NAMES = sys.argv[1], sys.argv[2:]


def jl(p):
    try:
        return json.load(open(p))
    except Exception:
        return None


tot = {'proj': [], 'fill': []}
for name in NAMES:
    n = 0
    while jl(f'{D}/{name}/access_{n + 1}.json'):
        a0 = {r['block']: r for r in jl(f'{D}/{name}/access_{n}.json')['full']['rows'] if not r.get('no_observation')}
        a1 = {r['block']: r for r in jl(f'{D}/{name}/access_{n + 1}.json')['full']['rows'] if not r.get('no_observation')}
        s0 = {s['id']: s for s in jl(f'{D}/{name}/state_{n}.json')['stocks']}
        s1 = {s['id']: s for s in jl(f'{D}/{name}/state_{n + 1}.json')['stocks']}
        common = [b for b in a0 if b in a1]
        add = {b: s1[b]['inmigrants'] - s0[b]['inmigrants'] for b in common}
        proj = [b for b in common if s1[b]['added'] > s0[b]['added']]
        fill = [b for b in common if add[b] > 0 and b not in proj]
        ctrl = [b for b in common if add[b] == 0]
        x = [a0[b]['impedance_mean'] for b in ctrl]
        y = [a1[b]['impedance_mean'] - a0[b]['impedance_mean'] for b in ctrl]
        mx, my = sum(x) / len(x), sum(y) / len(y)
        sxx = sum((u - mx) ** 2 for u in x)
        beta = sum((u - mx) * (v - my) for u, v in zip(x, y)) / sxx
        res = lambda b: (a1[b]['impedance_mean'] - a0[b]['impedance_mean']) - (my + beta * (a0[b]['impedance_mean'] - mx))
        rp = [res(b) for b in proj]
        rf = [res(b) for b in fill]
        tot['proj'] += rp
        tot['fill'] += rf
        print(name, n, 'slope', round(beta, 3), 'ctrl', len(ctrl), 'proj', len(proj), 'mean resid x1e3', round(1e3 * sum(rp) / max(1, len(rp)), 2),
              'fill', len(fill), round(1e3 * sum(rf) / max(1, len(rf)), 2),
              'raw proj d x1e3', round(1e3 * sum(a1[b]['impedance_mean'] - a0[b]['impedance_mean'] for b in proj) / max(1, len(proj)), 2))
        n += 1
for k, v in tot.items():
    m = sum(v) / len(v)
    sd = (sum((u - m) ** 2 for u in v) / (len(v) - 1)) ** 0.5
    print('ALL', k, len(v), 'mean residual x1e3', round(1e3 * m, 3), 'se x1e3', round(1e3 * sd / len(v) ** 0.5, 3))
