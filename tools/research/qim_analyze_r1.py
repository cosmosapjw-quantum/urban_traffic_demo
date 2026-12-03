#!/usr/bin/env python3
"""R1 analysis (stdlib only).

1. v3-legacy regression: the v4 binary with holes=step;source=step;merge=index against the
   previous round's receipts (every statistic equal; identities, digests of the re-encoded
   state, wall times excluded).
2. Event-time sources (v4 default) against the step-end rule (v3): source wait and stop-line
   (queue) wait per car, step refinement 10/5/2.5 s, the T04 criteria of the V1 plan
   (underloaded mean |m(dt) - m(dt/2)| <= max(1 s, 2 %); completion curve <= 2 % of demand),
   per-link entries.
3. Through-link bottleneck (cell 44, factor 0.1 / 0.2 on [21600, 36000)) at 10/5/2.5/1.25 s:
   spillback onset, extent, speed, recovery, delay (blocked criterion of the previous round).
4. Restart equality (save at 30,000 s, fresh-process resume).

usage: analyze_r1.py R1_DIR OLD_T04_DIR OLD_G4C_DIR OUT_JSON
"""
import json
import math
import os
import sys
import shutil
import subprocess
import tempfile

R1, T04, G4C, OUT = sys.argv[1:5]
CITIES = ['valley', 'river', 'coastal']
IGNORE = {'sha256', 'state_bytes', 'wall_s', 'executable_sha256', 'model_identity', 'run_spec', 'timing_s', 'peak_rss_bytes'}


def load(d, n):
    p = os.path.join(d, n + '.json')
    return json.load(open(p)) if os.path.exists(p) else None


def diff(a, b, path='', out=None):
    out = [] if out is None else out
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            if k in IGNORE:
                continue
            if k not in a or k not in b:
                out.append(path + '/' + k + ' (missing)')
            else:
                diff(a[k], b[k], path + '/' + k, out)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            out.append(path + ' (length %d vs %d)' % (len(a), len(b)))
        else:
            for i, (x, y) in enumerate(zip(a, b)):
                diff(x, y, path + '[%d]' % i, out)
    elif a != b:
        out.append(path)
    return out


# Native day aggregation. Independent legacy/bottleneck comparisons remain here.
def native_metrics():
    paths = []
    for city in CITIES:
        for d in (R1, T04):
            names = [os.path.join(d, f'{city}_dt{dt}_kw.json') for dt in ('10', '5', '2.5')]
            if all(os.path.isfile(p) for p in names):
                paths.extend(names)
        sq = os.path.join(R1, f'{city}_dt10_sq.json')
        if os.path.isfile(sq):
            paths.append(sq)
    paths = sorted(set(paths))
    if not paths:
        return {}
    native = os.getenv('METROFLOW_QIM_TRIP_REPORT') or shutil.which('metroflow-qim-trip-report')
    if not native:
        raise RuntimeError('metroflow-qim-trip-report required for R1 day metrics')
    with tempfile.TemporaryDirectory() as td:
        out = os.path.join(td, 'r1.json')
        subprocess.run([native, 'r1-metrics', out, *paths], check=True)
        with open(out) as fp:
            return json.load(fp)
METRICS = native_metrics()
def metrics(d, n):
    return METRICS[os.path.join(d, n + '.json')]


def curve_err(a, b, total):
    hb = dict(b['cum_hourly'])
    return max((abs(x - hb.get(h, 0.0)) for h, x in a['cum_hourly']), default=0.0) / total


def link_diff(a, b):
    if a['entered_noon'] is None or b['entered_noon'] is None:
        return None
    x, y = a['entered_noon'], b['entered_noon']
    tot = sum(y)
    d = [abs(p - q) for p, q in zip(x, y)]
    big = [i for i, (p, q) in enumerate(zip(x, y)) if q >= 50 and abs(p - q) > 0.05 * q]
    return {'l1_over_total': sum(d) / tot if tot else None, 'max_abs': max(d), 'cells_ge50_off_by_gt5pct': len(big)}


res = {'legacy_regression': {}, 'event_sources': {}, 'bottleneck': {}, 'restart': {}}
for c in CITIES:
    new, old = load(R1, f'{c}_dt10_kwlegacy'), load(T04, f'{c}_dt10_kw')
    if new and old:
        d = diff(new, old)
        res['legacy_regression'][c] = {'equal': not d, 'differences': d[:20], 'n_differences': len(d),
                                       'identity_new': new['model_identity'], 'identity_old': old['model_identity']}
for c in CITIES:
    cr = {}
    for lab, d, pat in [('v4', R1, '%s_dt%s_kw'), ('v3', T04, '%s_dt%s_kw')]:
        runs = {dt: os.path.isfile(os.path.join(d, pat % (c, dt) + '.json')) for dt in ['10', '5', '2.5']}
        if not all(runs.values()):
            continue
        ms = {dt: metrics(d, pat % (c, dt)) for dt in runs}
        total = sum(ms['2.5']['offered'])
        rows = {}
        for key in ['out_mean', 'ret_mean', 'road_mean', 'out_p95', 'source_wait_per_car_s', 'stop_line_wait_per_car_s', 'mean_on_road_06_22', 'peak_on_road']:
            a, b, cc = ms['10'][key], ms['5'][key], ms['2.5'][key]
            e1, e2 = abs(a - b), abs(b - cc)
            p = math.log2(e1 / e2) if e1 > 0 and e2 > 0 else None
            rows[key] = {'dt10': a, 'dt5': b, 'dt2.5': cc, 'err_10_vs_5': e1, 'err_5_vs_2.5': e2, 'observed_order': p}
        crit = {}
        for (x, y, l) in [(ms['10'], ms['5'], '10_vs_5'), (ms['5'], ms['2.5'], '5_vs_2.5'), (ms['10'], ms['2.5'], '10_vs_2.5')]:
            tol = max(1.0, 0.02 * y['out_mean'])
            crit[l] = {'outward_mean_abs_err_s': abs(x['out_mean'] - y['out_mean']), 'tolerance_s': tol,
                       'outward_pass': abs(x['out_mean'] - y['out_mean']) <= tol,
                       'return_mean_abs_err_s': abs(x['ret_mean'] - y['ret_mean']),
                       'return_pass': abs(x['ret_mean'] - y['ret_mean']) <= max(1.0, 0.02 * y['ret_mean']),
                       'completion_curve_err_frac': curve_err(x, y, total), 'curve_pass': curve_err(x, y, total) <= 0.02,
                       'link_entries_noon': link_diff(x, y)}
        cr[lab] = {'observables': rows, 'T04': crit, 'left_on_road': {dt: ms[dt]['left_on_road'] for dt in ms},
                   'completed': {dt: ms[dt]['completed'] for dt in ms}, 'stuck_end': {dt: ms[dt]['stuck_end'] for dt in ms},
                   'wall_s': {dt: ms[dt]['wall_s'] for dt in ms}, 'peak_rss_bytes': {dt: ms[dt]['peak_rss_bytes'] for dt in ms},
                   'identity': ms['10']['identity']}
    if 'v4' in cr and 'v3' in cr:
        cr['v4_minus_v3'] = {dt: {k: cr['v4']['observables'][k]['dt' + dt] - cr['v3']['observables'][k]['dt' + dt]
                                  for k in ['out_mean', 'road_mean', 'source_wait_per_car_s', 'stop_line_wait_per_car_s']} for dt in ['10', '5', '2.5']}
    sq = os.path.isfile(os.path.join(R1, f'{c}_dt10_sq.json'))
    if sq:
        cr['sq_dt10_v4'] = {k: v for k, v in metrics(R1, f'{c}_dt10_sq').items() if k not in ('cum_hourly', 'entered_noon')}
    res['event_sources'][c] = cr


# Scientific bottleneck reductions are native; preserve historical comparison and presentation.
native = os.getenv('METROFLOW_QIM_TRIP_REPORT') or shutil.which('metroflow-qim-trip-report')
if not native:
    raise RuntimeError('metroflow-qim-trip-report required for R1 bottleneck summary')
with tempfile.TemporaryDirectory() as td:
    out = os.path.join(td, 'bottleneck.json')
    subprocess.run([native, 'r1-bottleneck', R1, T04, G4C, out], check=True)
    with open(out) as fp:
        res['bottleneck'] = json.load(fp)

cont, resumed = load(R1, 'valley_dt10_kw'), load(R1, 'restart_valley_resume')
if cont and resumed:
    res['restart'] = {'continuous_end_sha256': cont['state_digests'][-1]['sha256'], 'resumed_end_sha256': resumed['state_digests'][-1]['sha256'],
                      'equal': cont['state_digests'][-1]['sha256'] == resumed['state_digests'][-1]['sha256'],
                      'statistics_differences': diff({k: cont[k] for k in ['vehicles', 'car_travel_time_s', 'road_totals', 'road_ledger_by_class']},
                                                     {k: resumed.get(k) for k in ['vehicles', 'car_travel_time_s', 'road_totals', 'road_ledger_by_class']})}
json.dump(res, open(OUT, 'w'), indent=1)
for c, v in res['legacy_regression'].items():
    print('LEGACY', c, v['equal'], v['n_differences'], v['differences'][:5])
for c, cr in res['event_sources'].items():
    for lab in ['v3', 'v4']:
        if lab not in cr:
            continue
        o = cr[lab]['observables']
        t = cr[lab]['T04']
        print(c, lab, 'out %.2f/%.2f/%.2f' % (o['out_mean']['dt10'], o['out_mean']['dt5'], o['out_mean']['dt2.5']),
              'srcwait %.2f/%.2f/%.2f' % (o['source_wait_per_car_s']['dt10'], o['source_wait_per_car_s']['dt5'], o['source_wait_per_car_s']['dt2.5']),
              'stopwait %.2f/%.2f/%.2f' % (o['stop_line_wait_per_car_s']['dt10'], o['stop_line_wait_per_car_s']['dt5'], o['stop_line_wait_per_car_s']['dt2.5']),
              '| T04 10v5', t['10_vs_5']['outward_pass'], round(t['10_vs_5']['outward_mean_abs_err_s'], 2),
              '5v2.5', t['5_vs_2.5']['outward_pass'], round(t['5_vs_2.5']['outward_mean_abs_err_s'], 2),
              'curve %.4f/%.4f' % (t['10_vs_5']['completion_curve_err_frac'], t['5_vs_2.5']['completion_curve_err_frac']),
              'links', t['10_vs_2.5']['link_entries_noon'], 'left', cr[lab]['left_on_road'])
for k, v in res['bottleneck'].items():
    print('BN', k, json.dumps({x: v[x] for x in ['left_on_road_24h', 'added_wait_veh_s', 'outward_mean_s', 'outward_max_s', 'cells_blocked',
                                                'spillback_onset_s', 'farthest_blocked_distance_m', 'effective_spillback_speed_m_s',
                                                'recovered_cells', 'recovery_last_s_after_removal', 'stuck_end']}))
print('RESTART', json.dumps(res['restart'])[:400])
