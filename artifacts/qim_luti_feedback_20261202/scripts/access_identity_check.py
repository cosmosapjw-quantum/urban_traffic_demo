#!/usr/bin/env python3
"""Ledger identities of every full-denominator access record of the LUTI campaigns:
per block requested = completed + unreachable + unfinished + unsupported, stranded <= unfinished,
within_budget[0] <= within_budget[1] <= completed, no_observation iff requested = 0; city totals equal
the block sums; requested outward legs = calendar work + service legs of the day's manifest
(min(0.5 P, J) + min(0.2 P, J)). usage: access_identity_check.py LUTI_DIR"""
import glob, json, math, sys

D = sys.argv[1]
bad, n = [], 0
for f in sorted(glob.glob(f'{D}/*/access_*.json')):
    a = json.load(open(f))
    full = a['full']
    tot = {k: 0.0 for k in ['requested', 'completed', 'unreachable', 'unfinished', 'unsupported', 'stranded']}
    res = 0
    for r in full['rows']:
        s = r['completed'] + r['unreachable'] + r['unfinished'] + r['unsupported']
        if abs(s - r['requested']) > 1e-9 or r['stranded'] > r['unfinished'] + 1e-9 \
                or not (r['within_budget'][0] <= r['within_budget'][1] <= r['completed'] + 1e-9) \
                or bool(r['no_observation']) != (r['requested'] == 0):
            bad.append((f, r['block']))
        for k in tot:
            tot[k] += r[k]
        res += r['residents']
    if any(abs(tot[k] - full['totals'][k]) > 1e-6 for k in tot):
        bad.append((f, 'totals'))
    P = res
    J = full['total_opportunities']
    want = min(0.5 * P, J) + min(0.2 * P, J)
    if abs(full['totals']['requested'] - want) > 1.0 + 1e-9:
        bad.append((f, f'requested {full["totals"]["requested"]} vs calendar {want}'))
    n += 1
print('records', n, 'violations', len(bad))
for b in bad[:20]:
    print(b)
