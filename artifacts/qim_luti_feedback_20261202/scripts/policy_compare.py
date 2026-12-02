#!/usr/bin/env python3
"""Policy and feedback comparison of LUTI campaigns (reads campaign outputs only).
usage: policy_compare.py LUTI_DIR OUT.json REF CAMPAIGN..."""
import json, os, sys

D, OUT, REF, NAMES = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]


def jl(p):
    try:
        return json.load(open(p))
    except Exception:
        return None


def stocks(d, n):
    st = jl(f'{D}/{d}/state_{n}.json')
    return {s['id']: s for s in st['stocks']} if st else None


def rows(d, n):
    a = jl(f'{D}/{d}/access_{n}.json')
    return {r['block']: r for r in a['full']['rows']}, a['full'] if a else (None, None)


out = {}
for name in [REF] + NAMES:
    eps = []
    n = 0
    while os.path.exists(f'{D}/{name}/access_{n}.json'):
        acc, full = rows(name, n)
        st = stocks(name, n)
        st1 = stocks(name, n + 1)
        res = {b: s['original'] + s['inmigrants'] for b, s in st.items()}
        city_imp = sum(res[b] * acc[b]['impedance_mean'] for b in res if b in acc) / max(1, sum(res[b] for b in res if b in acc))
        e = {'epoch': n, 'population': sum(res.values()), 'requested': full['totals']['requested'], 'completed': full['totals']['completed'],
             'unreachable': full['totals']['unreachable'], 'unfinished': full['totals']['unfinished'],
             'requested_per_resident': full['totals']['requested'] / sum(res.values()), 'city_impedance': city_imp}
        if st1:
            add = {b: st1[b]['inmigrants'] - st[b]['inmigrants'] for b in st}
            proj = [b for b in st if st1[b]['added'] > st[b]['added']]
            placed = sum(add.values())
            if placed:
                e['inmigrant_impedance'] = sum(add[b] * acc[b]['impedance_mean'] for b in add if add[b] and b in acc) / placed
            e['project_blocks'] = sorted(proj, key=lambda x: int(x) if x.isdigit() else x)
            nxt, _ = rows(name, n + 1)
            if nxt and proj:
                # Feedback: realized impedance change of the project blocks vs the rest, day n -> n+1.
                d_proj = sum(nxt[b]['impedance_mean'] - acc[b]['impedance_mean'] for b in proj) / len(proj)
                rest = [b for b in acc if b not in proj and b in nxt and not acc[b].get('no_observation')]
                d_rest = sum(nxt[b]['impedance_mean'] - acc[b]['impedance_mean'] for b in rest) / len(rest)
                e['feedback_impedance_change'] = {'project_blocks': d_proj, 'other_blocks': d_rest}
        eps.append(e)
        n += 1
    out[name] = eps
# Where growth went relative to the reference policy (in-migrants by block at the last epoch).
cmp = {}
ref_last = stocks(REF, len(out[REF]) - 1)
for name in NAMES:
    last = stocks(name, len(out[name]) - 1)
    if not last or not ref_last or set(last) != set(ref_last):
        continue
    moved = sum(abs(last[b]['inmigrants'] - ref_last[b]['inmigrants']) for b in last) / 2
    tot = sum(s['inmigrants'] for s in last.values())
    pa = {b for b in last if last[b]['added'] > 0}
    pr = {b for b in ref_last if ref_last[b]['added'] > 0}
    cmp[name] = {'inmigrants': tot, 'inmigrants_placed_differently': moved, 'share': moved / max(1, tot),
                 'project_blocks': len(pa), 'project_blocks_shared_with_ref': len(pa & pr)}
json.dump({'epochs': out, 'vs_reference': cmp, 'reference': REF}, open(OUT, 'w'), indent=1)
for name, eps in out.items():
    for e in eps:
        fb = e.get('feedback_impedance_change')
        print(name, e['epoch'], e['population'], e['requested'], round(e['requested_per_resident'], 4), e['completed'], e['unreachable'], e['unfinished'],
              round(e['city_impedance'], 4), round(e.get('inmigrant_impedance', float('nan')), 4),
              (round(fb['project_blocks'] * 1e3, 2), round(fb['other_blocks'] * 1e3, 2)) if fb else None, ','.join(e.get('project_blocks', [])))
for name, c in cmp.items():
    print('vs', REF, name, c)
