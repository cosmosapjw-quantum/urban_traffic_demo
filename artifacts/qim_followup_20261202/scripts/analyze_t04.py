#!/usr/bin/env python3
"""T04 error separation from QIM receipts (stdlib only).

Same-law time-grid error (dt 10 -> 5 -> 2.5 s), model-form difference between laws, input
distribution error from replica scaling (m = 1, 2, 4) and the T04 criteria of the V1 plan:
underloaded mean error <= max(1 s, 2 %) against the dt/2 reference; completion-curve error
<= 2 % of total demand. usage: analyze_t04.py T04_DIR OUT_JSON
"""
import json
import math
import os
import sys

D, OUT = sys.argv[1], sys.argv[2]
CITIES = ['valley', 'river', 'coastal']
LAWS = ['sq', 'kw', 'pq']


def load(name):
    p = os.path.join(D, name + '.json')
    if not os.path.exists(p):
        return None
    r = json.load(open(p))
    m = r.get('replica_scale', 1) or 1
    tt = r['car_travel_time_s']
    hourly = r['hourly']
    cum, acc = [], 0.0
    for h in hourly:
        acc += h['sinks'] / m
        cum.append((h['hour'], acc))
    on = [row[1] / m for row in r['series_per_minute']]
    return {
        'out_mean': tt['outward_release_to_completion']['mean'], 'ret_mean': tt['return_release_to_completion']['mean'],
        'road_mean': tt['road_offer_to_exit']['mean'], 'out_p95': tt['outward_release_to_completion']['p95'],
        'peak_on_road': max(on) if on else None, 'mean_on_road_06_22': sum(on[360:1320]) / max(len(on[360:1320]), 1),
        'completed': [x / m for x in r['vehicles']['completed']], 'offered': [x / m for x in r['vehicles']['offered']],
        'left_on_road': r['vehicles']['on_road'] / m, 'cum_hourly': cum, 'replica': m,
        'sim_s': r['timing_s'].get('simulation'), 'end_sha': r['state_digests'][-1]['sha256'],
    }


def curve_err(a, b, total):
    hb = dict(b['cum_hourly'])
    return max((abs(x - hb.get(h, 0.0)) for h, x in a['cum_hourly']), default=0.0) / total


res = {'criteria': 'underloaded mean |m(dt) - m(dt/2)| <= max(1 s, 2 % of m(dt/2)); completion curve max hourly |C(dt)-C(dt/2)| <= 2 % of total demand',
       'cities': {}}
for c in CITIES:
    cres = {'time_grid': {}, 'model_form': {}, 'replica': {}}
    runs = {(law, dt): load(f'{c}_dt{dt}_{law}') for law in LAWS for dt in ['10', '5', '2.5']}
    for law in LAWS:
        r10, r5, r25 = runs[(law, '10')], runs[(law, '5')], runs[(law, '2.5')]
        if not (r10 and r5 and r25):
            continue
        total = sum(r25['offered'])
        rows = {}
        for key in ['out_mean', 'ret_mean', 'road_mean', 'mean_on_road_06_22', 'peak_on_road']:
            a, b, cc = r10[key], r5[key], r25[key]
            e1, e2 = abs(a - b), abs(b - cc)
            p = math.log2(e1 / e2) if e1 > 0 and e2 > 0 else None
            rich = cc + (cc - b) / (2 ** p - 1) if p and p > 0.3 else None
            rows[key] = {'dt10': a, 'dt5': b, 'dt2.5': cc, 'err_10_vs_5': e1, 'err_5_vs_2.5': e2, 'observed_order': p,
                         'richardson': rich}
        crit = {}
        for (x, y, lab) in [(r10, r5, '10_vs_5'), (r5, r25, '5_vs_2.5')]:
            m_ref = y['out_mean']
            crit[lab] = {'outward_mean_abs_err_s': abs(x['out_mean'] - m_ref), 'tolerance_s': max(1.0, 0.02 * m_ref),
                         'outward_pass': abs(x['out_mean'] - m_ref) <= max(1.0, 0.02 * m_ref),
                         'return_mean_abs_err_s': abs(x['ret_mean'] - y['ret_mean']),
                         'return_pass': abs(x['ret_mean'] - y['ret_mean']) <= max(1.0, 0.02 * y['ret_mean']),
                         'completion_curve_err_frac': curve_err(x, y, total),
                         'curve_pass': curve_err(x, y, total) <= 0.02,
                         'left_on_road': [x['left_on_road'], y['left_on_road']]}
        cres['time_grid'][law] = {'observables': rows, 'T04': crit}
    base = runs.get(('sq', '2.5'))
    for law in ['kw', 'pq']:
        r = runs.get((law, '2.5'))
        if base and r:
            cres['model_form'][f'{law}_minus_sq_at_dt2.5'] = {k: (r[k] - base[k]) / base[k] for k in ['out_mean', 'ret_mean', 'road_mean', 'mean_on_road_06_22', 'peak_on_road']}
    for law in ['sq', 'kw']:
        r1, r2, r4 = runs.get((law, '10')), load(f'{c}_dt10_{law}m2'), load(f'{c}_dt10_{law}m4')
        if r1 and r2 and r4:
            rows = {}
            for k in ['out_mean', 'ret_mean', 'road_mean', 'mean_on_road_06_22', 'peak_on_road']:
                lim = r4[k] + (r4[k] - r2[k])  # first order in 1/m
                rows[k] = {'m1': r1[k], 'm2': r2[k], 'm4': r4[k], 'extrapolated_m_inf_first_order': lim,
                           'm1_minus_limit_rel': (r1[k] - lim) / lim if lim else None}
            cres['replica'][law] = rows
    res['cities'][c] = cres
json.dump(res, open(OUT, 'w'), indent=1)
for c, cres in res['cities'].items():
    for law, v in cres['time_grid'].items():
        o = v['observables']['out_mean']
        t = v['T04']
        print(c, law, 'out_mean %.2f/%.2f/%.2f' % (o['dt10'], o['dt5'], o['dt2.5']), 'order', None if o['observed_order'] is None else round(o['observed_order'], 2),
              'T04 10v5', t['10_vs_5']['outward_pass'], round(t['10_vs_5']['outward_mean_abs_err_s'], 2), 'curve %.4f' % t['10_vs_5']['completion_curve_err_frac'],
              '| 5v2.5', t['5_vs_2.5']['outward_pass'], round(t['5_vs_2.5']['outward_mean_abs_err_s'], 2), 'curve %.4f' % t['5_vs_2.5']['completion_curve_err_frac'])
    for k, v in cres['model_form'].items():
        print(c, k, {a: round(b, 4) for a, b in v.items()})
    for law, rows in cres['replica'].items():
        print(c, 'replica', law, {k: (round(v['m1'], 2), round(v['m2'], 2), round(v['m4'], 2), None if v['m1_minus_limit_rel'] is None else round(v['m1_minus_limit_rel'], 4)) for k, v in rows.items()})
