#!/usr/bin/env python3
"""Legacy (survivor mean) vs full-denominator D08 inputs on one completed day (reporting only).
usage: adapter_compare.py ACCESS_JSON [ACCESS_JSON ...]"""
import json, sys


def rank(xs):
    o = sorted(range(len(xs)), key=lambda i: xs[i])
    r = [0.0] * len(xs)
    i = 0
    while i < len(o):
        j = i
        while j + 1 < len(o) and xs[o[j + 1]] == xs[o[i]]:
            j += 1
        for k in range(i, j + 1):
            r[o[k]] = (i + j) / 2
        i = j + 1
    return r


def spearman(a, b):
    ra, rb = rank(a), rank(b)
    n = len(a)
    ma, mb = sum(ra) / n, sum(rb) / n
    num = sum((x - ma) * (y - mb) for x, y in zip(ra, rb))
    den = (sum((x - ma) ** 2 for x in ra) * sum((y - mb) ** 2 for y in rb)) ** 0.5
    return num / den if den else float('nan')


for p in sys.argv[1:]:
    a = json.load(open(p))
    full = {r['block']: r for r in a['full']['rows'] if not r.get('no_observation')}
    d08 = {r['block']: r for r in a['realized']['d08_rows']}
    snap = [s for s in a['snapshots'] if abs(s['t'] - 28800) < 1e-6][0]
    exp = {r['block']: r['composite'][2] for r in snap['blocks']}
    blocks = sorted(set(full) & set(d08) & set(exp))
    leg_el = {b: d08[b]['mean_s'] <= 1800 for b in blocks}
    full_el = {b: (full[b]['median_full_s'] is not None and full[b]['median_full_s'] <= 1800) for b in blocks}
    imp = [full[b]['impedance_mean'] for b in blocks]
    ex = [exp[b] for b in blocks]
    cond = [full[b]['conditional_mean_s'] for b in blocks]
    p_c = [full[b]['completion_probability'] for b in blocks]
    top = lambda xs, k=10: set(b for _, b in sorted(zip(xs, blocks), reverse=True)[:k])
    # survivor-bias pattern: low survivor mean but low completion
    worst_completion = sorted(blocks, key=lambda b: full[b]['completion_probability'])[:10]
    out = {
        'access': p, 'blocks': len(blocks),
        'eligible_legacy': sum(leg_el.values()), 'eligible_full': sum(full_el.values()),
        'legacy_only': [b for b in blocks if leg_el[b] and not full_el[b]], 'full_only': [b for b in blocks if full_el[b] and not leg_el[b]],
        'spearman_expected_vs_realized_impedance': spearman(ex, imp),
        'spearman_survivor_mean_vs_completion': spearman(cond, p_c),
        'top10_overlap_expected_vs_realized': len(top(ex) & top(imp)),
        'completion_probability_range': [min(p_c), max(p_c)], 'survivor_mean_range_s': [min(cond), max(cond)],
        'lowest_completion_blocks': [[b, round(full[b]['completion_probability'], 3), round(full[b]['conditional_mean_s']), full[b]['median_full_s'] and round(full[b]['median_full_s'])] for b in worst_completion],
    }
    print(json.dumps(out, indent=1))
