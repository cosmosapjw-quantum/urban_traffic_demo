#!/usr/bin/env python3
"""Independent invariant check of qim-road-v4 crossing events (stdlib only).

Input: the JSON exported by the Rust test `qim_export_reference_cases` (network, offers and every
crossing event [atom, from, to (-1 = sink), start, end]). The script does not replay the law; it
checks properties the v4 law must satisfy whatever its internal order:

* storage: at every crossing into a cell that no route starts on, the footprints of the vehicles
  on it, of the storage not yet released (kinematic wave: departures whose hole has not travelled
  back, release = departure + L/w; spatial queue: departures of the same step) and of the entering
  vehicle fit its storage (point queue: no storage);
* FIFO: vehicles leave every cell that no route starts on in the order they entered it;
* capacity contract: on every approach, the crossings in any window [a, b] do not exceed the send
  capacity integrated over the green time of the window plus one vehicle; into every receiving
  cell, the entries do not exceed its receiving capacity times the window plus its number of
  incoming approaches;
* causality of sources: no atom leaves its first cell before its offer time plus the free
  traversal of that cell at the class's maximum speed;
* each atom's crossings follow its route in non-decreasing time.

usage: qim_v4_invariants.py CASES.json
"""
import json
import sys

EPS = 1e-6


def check_case(c):
    law = c['law']
    kw = law.startswith('kinematic-wave')
    pq = law.startswith('point-queue')
    dt = c['dt']
    groups, classes, paths, routes = c['groups'], c['classes'], c['paths'], c['routes']
    signals = c['signals']
    w = c['wave_speed']
    first_cells = {p[0] for p in paths}
    tag_of, birth = {}, {}
    for t0, atom, tag in c['offers']:
        tag_of[atom] = tag
        birth[atom] = t0
    fp = {a: classes[routes[tag][1]][12] for a, tag in tag_of.items()}
    vmax = {a: classes[routes[tag][1]][0] for a, tag in tag_of.items()}
    ev = c['events']
    out = {'storage': 0, 'fifo': 0, 'approach_capacity': 0, 'receive_capacity': 0, 'source_causality': 0, 'route_order': 0}
    worst = {'storage_m': 0.0, 'approach_excess_veh': 0.0, 'receive_excess_veh': 0.0}
    n = len(groups)
    entries = {j: [] for j in range(n)}
    exits = {j: [] for j in range(n)}
    # Equal crossing times keep the emission order (the order in which the node processed them).
    for idx, (atom, frm, to, start, end) in enumerate(ev):
        exits[frm].append((start, idx, atom))
        if to >= 0:
            entries[to].append((start, idx, atom))
    entries = {j: [(x, a) for x, _, a in sorted(v)] for j, v in entries.items()}
    exits = {j: [(x, a) for x, _, a in sorted(v)] for j, v in exits.items()}
    # storage and FIFO on cells without sources
    for j in range(n):
        if j in first_cells:
            continue
        ent = entries[j]
        ex = exits[j]
        if not pq:
            for k, (tau, atom) in enumerate(ent):
                on = sum(fp[a] for (x, a) in ent[:k]) - sum(fp[a] for (x, a) in ex if x <= tau + EPS)
                if kw:
                    held = sum(fp[a] for (x, a) in ex if x <= tau + EPS and x + groups[j][0] / w > tau + EPS)
                else:
                    step0 = dt * int((tau + EPS) // dt)
                    held = sum(fp[a] for (x, a) in ex if step0 - EPS <= x <= tau + EPS)
                need = on + held + fp[atom]
                if need > groups[j][4] + EPS:
                    out['storage'] += 1
                    worst['storage_m'] = max(worst['storage_m'], need - groups[j][4])
        order_in = [a for _, a in ent]
        order_out = [a for _, a in ex]
        if order_out != order_in[:len(order_out)]:
            out['fifo'] += 1

    def green_time(i, a, b):
        sig = signals[i]
        if sig is None:
            return b - a
        cyc, g, off = sig
        # integrate the green indicator on [a, b] on a fine grid of the cycle boundaries
        total, t = 0.0, a
        while t < b - 1e-12:
            ph = (t - off) % cyc
            if ph < g:
                nxt = min(b, t + (g - ph))
                total += nxt - t
            else:
                nxt = min(b, t + (cyc - ph))
            t = nxt
        return total

    for i in range(n):
        times = sorted(x for x, _ in exits[i])
        for k1 in range(len(times)):
            for k2 in range(k1, len(times)):
                a, b = times[k1], times[k2]
                cap = groups[i][3] * green_time(i, a, b) + 1.0
                cnt = k2 - k1 + 1
                if cnt > cap + EPS:
                    out['approach_capacity'] += 1
                    worst['approach_excess_veh'] = max(worst['approach_excess_veh'], cnt - cap)
    incoming_count = {}
    for node in c['incoming']:
        for i in node:
            for p in paths:
                for k in range(len(p) - 1):
                    if p[k] == i:
                        incoming_count.setdefault(p[k + 1], set()).add(i)
    for j in range(n):
        times = sorted(x for x, _ in entries[j])
        kj = len(incoming_count.get(j, ()))
        for k1 in range(len(times)):
            for k2 in range(k1, len(times)):
                a, b = times[k1], times[k2]
                cap = groups[j][2] * (b - a) + kj
                cnt = k2 - k1 + 1
                if cnt > cap + EPS:
                    out['receive_capacity'] += 1
                    worst['receive_excess_veh'] = max(worst['receive_excess_veh'], cnt - cap)
    by_atom = {}
    for atom, frm, to, start, end in ev:
        by_atom.setdefault(atom, []).append((start, frm, to))
    for atom, rows in by_atom.items():
        path = paths[routes[tag_of[atom]][0]]
        first = rows[0]
        if first[1] == path[0] and first[0] + EPS < birth[atom] + groups[path[0]][0] / vmax[atom]:
            out['source_causality'] += 1
        seq = [r[1] for r in rows]
        times = [r[0] for r in rows]
        if seq != path[:len(seq)] or any(times[k + 1] + EPS < times[k] for k in range(len(times) - 1)):
            out['route_order'] += 1
    return out, worst, len(ev)


def main():
    cases = json.load(open(sys.argv[1]))
    total = {}
    worst = {}
    events = 0
    for c in cases:
        o, w, ne = check_case(c)
        events += ne
        for k, v in o.items():
            total[k] = total.get(k, 0) + v
        for k, v in w.items():
            worst[k] = max(worst.get(k, 0.0), v)
    ok = all(v == 0 for v in total.values())
    print(json.dumps({'cases': len(cases), 'events': events, 'violations': total, 'worst': worst, 'pass': ok}))
    sys.exit(0 if ok else 1)


if __name__ == '__main__':
    main()
