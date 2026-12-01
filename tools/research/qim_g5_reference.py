#!/usr/bin/env python3
"""G5 independent references for the QIM road laws (stdlib only).

Reads the fixtures written by the ignored Rust test `qim_export_g5_cases` and compares them
with references that do not use the QIM code:

* corridor bottleneck: LWR theory with a trapezoidal fundamental diagram (free speed v,
  capacity q_c, jam density k_j, backward wave speed w). Shock speed of the queue tail
  u = (q_u - q_b) / (k_b - k_u), k_u = q_u / v, k_b = k_j - q_b / w; congested link load
  k_b L; after the bottleneck is removed, the recovery front travels upstream at w.
  The spatial queue keeps every vehicle of a link in its storage at jam spacing, which
  gives its own prediction u_SQ = (q_u - q_b) / (k_j - k_u) and load k_j L; the
  difference between the two predictions is a property of the representation, not a
  defect, and the measured spatial-queue numbers are compared with u_SQ;
* merge: shares of a progressive-filling merge of two saturated approaches with weights;
* FIFO diverge: a blocked branch stops the whole approach (head-of-line blocking);
* free traversal: independent RK4 integration of dv/dt = clamp((T - v)/tau, -b, a);
* finite storage: floor(storage / footprint) vehicles in a blocked cell.

usage: python3 -I tools/research/qim_g5_reference.py G5_CASES_JSON [REPORT_JSON]
exit status 0 iff every check passes.
"""
import json
import math
import sys


def first(ts, pred):
    for t, x in ts:
        if pred(x):
            return t
    return None


def corridor(c, report):
    n, L = c['links'], c['length_m']
    kj = c['lanes'] / c['footprint_m']
    qc, v, qu = c['capacity_veh_s'], c['free_speed_m_s'], c['inflow_veh_s']
    t_on, t_off = c['cut_on_s'], c['cut_off_s']
    ok = True
    rows = []
    for r in c['runs']:
        dt, w, law, cut = r['dt'], r['wave_speed'], r['law'], r['cut_factor']
        qb = cut * qc
        ku = qu / v
        kb = kj - qb / w
        u_lwr = (qu - qb) / (kb - ku)
        u_sq = (qu - qb) / (kj - ku)
        counts = r['link_counts_per_step_then_source_pending']
        times = [dt * (i + 1) for i in range(len(counts))]
        per_link = []
        for j in range(n - 1):
            series = [(t, row[j]) for t, row in zip(times, counts)]
            during = [x for t, x in series if t_on < t <= t_off]
            plateau = max(during) if during else 0
            d_up = (n - 1 - j) * L
            d_down = (n - 2 - j) * L
            reached_lwr = t_on + d_up / u_lwr <= t_off
            # Spatial queue: every vehicle of a link counts at jam spacing, and space released
            # during a step is reused only at the next step, so a congested link holds
            # k_j L - q_b dt vehicles at step ends (derived from the law's step convention).
            k_sq = kj - qb * dt / L
            u_sq_dt = (qu - qb) / (k_sq - ku)
            pred_full = t_on + d_up / (u_sq_dt if law.startswith('spatial') else u_lwr)
            pred_load = (k_sq if law.startswith('spatial') else kb) * L
            t_full = first([(t, x) for t, x in series if t > t_on], lambda x: x >= plateau - 1) if plateau >= 0.5 * kb * L else None
            t_drop = first([(t, x) for t, x in series if t > t_off], lambda x: x <= plateau - 2) if t_full is not None else None
            per_link.append({'link': j, 'distance_up_m': d_up, 'distance_down_m': d_down, 'plateau': plateau,
                             'predicted_load': pred_load, 't_full': t_full, 'predicted_t_full': pred_full,
                             'lwr_t_full': t_on + d_up / u_lwr, 'sq_t_full_dt0': t_on + d_up / u_sq, 'reached_in_lwr': reached_lwr,
                             't_drop': t_drop, 'lwr_t_drop': t_off + d_down / w})
        sinks = r['sink_times']
        cut_flow = sum(1 for t in sinks if t_on + 600 <= t < t_off) / max(t_off - t_on - 600, 1)
        row = {'law': law, 'w': w, 'dt': dt, 'cut': cut, 'u_lwr': u_lwr, 'u_sq': u_sq, 'k_b_L': kb * L, 'k_j_L': kj * L,
               'bottleneck_flow_measured': cut_flow, 'bottleneck_flow_expected': qb, 'links': per_link}
        # Checks (declared before running): kinematic wave within dt + 2 vehicles of LWR onset
        # and load; spatial queue within the same tolerance of its own prediction; point queue
        # has no spillback beyond the bottleneck's approach link.
        # Declared tolerances: onset within 3 dt plus the time to load two vehicles,
        # (2 / (q_u - q_b)), load within 2 vehicles, recovery (kinematic wave) within 3 dt.
        checks = []
        tol_t = 3.0 * dt + 2.0 / max(qu - qb, 1e-9)
        if law.startswith('kinematic') or law.startswith('spatial'):
            for p in per_link:
                if p['t_full'] is not None and p['predicted_t_full'] <= t_off - tol_t:
                    checks.append(('onset', p['link'], p['t_full'], p['predicted_t_full'], abs(p['t_full'] - p['predicted_t_full']) <= tol_t))
                    checks.append(('load', p['link'], p['plateau'], p['predicted_load'], abs(p['plateau'] - p['predicted_load']) <= 2.0))
                    if law.startswith('kinematic') and p['t_drop'] is not None:
                        checks.append(('recovery', p['link'], p['t_drop'], p['lwr_t_drop'], abs(p['t_drop'] - p['lwr_t_drop']) <= 3.0 * dt))
        if law.startswith('point'):
            checks.append(('no_spillback', None, None, None, all(p['t_full'] is None for p in per_link[:-1])))
        checks.append(('bottleneck_flow', None, cut_flow, qb, abs(cut_flow - qb) <= 0.1 * qb + 1.0 / 600))
        row['checks'] = checks
        row['checks_passed'] = sum(1 for c in checks if c[-1])
        row['checks_total'] = len(checks)
        ok &= all(c[-1] for c in checks)
        rows.append(row)
    report['corridor'] = rows
    return ok


def merge(m, report):
    ev = m['events']
    a = sum(1 for e in ev if e[1] == 0 and e[2] == 2 and 600 <= e[4] < 3000)
    b = sum(1 for e in ev if e[1] == 1 and e[2] == 2 and 600 <= e[4] < 3000)
    wsum = sum(m['weights'])
    expect = [m['receive'] * w / wsum * 2400 for w in m['weights']]
    ok = abs(a - expect[0]) <= 3 and abs(b - expect[1]) <= 3
    report['merge'] = {'crossings': [a, b], 'expected_progressive_filling': expect, 'pass': ok}
    return ok


def diverge(d, report):
    ev = d['events']
    red0, red1 = d['red_on_branch_b']
    b_entries = sorted(e[4] for e in ev if e[2] == 2 and red0 <= e[4] < red1)
    full = int(d['branch_b_storage_m'] // 5.0)
    # After the branch is full during red, no vehicle may leave the approach (FIFO).
    t_block = None
    entered_b = [e[4] for e in ev if e[2] == 2]
    a_after = [e[4] for e in ev if e[1] == 0 and e[2] == 1 and red0 + 120 <= e[4] < red1]
    ok = len(a_after) == 0
    report['diverge'] = {'branch_b_capacity_cars': full, 'branch_b_entries_during_red': len(b_entries),
                         'approach_exits_to_a_after_blocking': len(a_after), 'pass': ok}
    return ok


def rk4_traversal(L, vmax, v0, cls):
    T = min(cls[0], vmax)
    tau, acc, brk = cls[1], cls[2], cls[3]

    def f(v):
        return max(-brk, min(acc, (T - v) / tau))
    h = 1e-3
    t, x, v = 0.0, 0.0, v0
    while True:
        k1 = f(v)
        k2 = f(v + 0.5 * h * k1)
        k3 = f(v + 0.5 * h * k2)
        k4 = f(v + h * k3)
        dv = h * (k1 + 2 * k2 + 2 * k3 + k4) / 6
        dx = h * (v + (v + dv)) / 2
        if x + dx >= L:
            # linear interpolation inside the last step
            return t + h * (L - x) / dx
        x += dx
        v += dv
        t += h


def free_traversal(fx, report):
    cls = fx['class']
    rows, worst = [], 0.0
    for L, vmax, v0, tq in fx['rows_len_vmax_v0_time']:
        tr = rk4_traversal(L, vmax, v0, cls)
        worst = max(worst, abs(tr - tq) / tq)
        rows.append([L, vmax, v0, tq, tr])
    ok = worst <= 1e-4
    report['free_traversal'] = {'rows_len_vmax_v0_qim_rk4': rows, 'max_rel_diff': worst, 'pass': ok}
    return ok


def storage(fs, report):
    expect = int(fs['storage_m'] // fs['footprint_m'])
    peaks = fs['peak_atoms_by_law']
    ok = all(p == expect for k, p in peaks.items() if not k.startswith('point')) and \
        all(p > expect for k, p in peaks.items() if k.startswith('point'))
    report['finite_storage'] = {'expected_cars': expect, 'peaks': peaks, 'pass': ok}
    return ok


def main():
    cases = json.load(open(sys.argv[1]))
    report = {}
    results = {
        'corridor': corridor(cases['corridor'], report),
        'merge': merge(cases['merge'], report),
        'diverge': diverge(cases['diverge'], report),
        'free_traversal': free_traversal(cases['free_traversal'], report),
        'finite_storage': storage(cases['finite_storage'], report),
    }
    report['results'] = results
    if len(sys.argv) > 2:
        json.dump(report, open(sys.argv[2], 'w'), indent=1)
    print(json.dumps(results))
    sys.exit(0 if all(results.values()) else 1)


if __name__ == '__main__':
    main()
