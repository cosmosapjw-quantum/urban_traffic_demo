#!/usr/bin/env python3
"""Summarize QIM receipts and compare pairs (stdlib only).

usage: analyze_city.py summary R1.json [R2.json ...]
       analyze_city.py compare A.json B.json [t0 t1]
"""
import json
import math
import os
import sys


def load(path):
    r = json.load(open(path))
    tfile = path[:-5] + '.time'
    wall = rss = None
    if os.path.exists(tfile):
        for line in open(tfile):
            if 'Elapsed (wall clock)' in line:
                v = line.split(': ')[-1].strip().split(':')
                wall = sum(float(x) * 60 ** i for i, x in enumerate(reversed(v)))
            if 'Maximum resident set size' in line:
                rss = int(line.split(':')[-1]) * 1024
    r['_wall'] = wall
    r['_rss'] = rss
    return r


def summary(r):
    v = r['vehicles']
    tt = r['car_travel_time_s']
    fr = r.get('freight', {})
    prod = r.get('product', {})
    end = r['state_digests'][-1]
    out = {
        'identity': r.get('model_identity'), 'spec': r.get('run_spec'),
        'offered': v['offered'], 'completed': v['completed'], 'on_road_end': v['on_road'], 'pending_end': v['pending_entry'],
        'out_mean': tt['outward_release_to_completion'].get('mean'), 'out_p95': tt['outward_release_to_completion'].get('p95'),
        'ret_mean': tt['return_release_to_completion'].get('mean'), 'road_mean': tt['road_offer_to_exit'].get('mean'),
        'max_atoms': r.get('max_atoms_on_road'), 'max_iter': r.get('max_node_iterations_per_step'),
        'cargo': r.get('cargo_kg'), 'trucks': [fr.get('trucks_dispatched'), fr.get('trucks_completed')],
        'consignments': [fr.get('consignments'), fr.get('consignments_delivered')],
        'delivery_delay': fr.get('consignment_delivery_delay_s'),
        'persons': r['persons'], 'bus': prod.get('bus'),
        'wall_s': r['_wall'], 'rss_gb': (r['_rss'] or 0) / 1e9, 'sim_s': r['timing_s'].get('simulation'),
        'build_s': r['timing_s'].get('original_registry_build'), 'end_sha': end['sha256'][:16],
        'stuck_end': {k: end.get('stuck_census', {}).get(k) for k in ['heads_waiting_physical', 'heads_waiting_reservation', 'physical_gridlock_cycles']},
    }
    return out


def series(r):
    return {row[0]: row[1] for row in r['series_per_minute']}


def compare(a, b, t0=6 * 3600, t1=22 * 3600):
    sa, sb = series(a), series(b)
    ts = sorted(t for t in sa if t in sb and t0 <= t <= t1)
    diffs = [(sb[t] - sa[t]) for t in ts]
    base = [sa[t] for t in ts]
    mean_rel = sum(abs(d) for d in diffs) / max(sum(base), 1e-9)
    max_rel = max((abs(d) / x for d, x in zip(diffs, base) if x >= 100), default=0.0)
    peak_a, peak_b = max(base, default=0), max((sb[t] for t in ts), default=0)
    ta = a['car_travel_time_s']['outward_release_to_completion']['mean']
    tb = b['car_travel_time_s']['outward_release_to_completion']['mean']
    return {'window_s': [t0, t1], 'samples': len(ts), 'on_road_mean_abs_rel_diff': mean_rel,
            'on_road_max_rel_diff_where_ge_100': max_rel, 'peak_a': peak_a, 'peak_b': peak_b,
            'outward_mean_a': ta, 'outward_mean_b': tb, 'outward_mean_rel_diff': (tb - ta) / ta if ta else None,
            'completed_a': a['vehicles']['completed'], 'completed_b': b['vehicles']['completed']}


if __name__ == '__main__':
    mode = sys.argv[1]
    if mode == 'summary':
        print(json.dumps({p: summary(load(p)) for p in sys.argv[2:]}, indent=1))
    else:
        a, b = load(sys.argv[2]), load(sys.argv[3])
        extra = [float(x) for x in sys.argv[4:6]]
        print(json.dumps(compare(a, b, *extra), indent=1))
