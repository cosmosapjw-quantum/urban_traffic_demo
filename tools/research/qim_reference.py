#!/usr/bin/env python3
"""Independent reference for the QIM road laws (spatial queue, point queue, kinematic wave).

qim-road-v3 additions: the whole-footprint admission rule (a head or a pending source atom
starts service only if the residual storage of its next cell holds its whole footprint, and
claims it at once), the point queue (no storage) and the kinematic wave (released storage
reaches the upstream end after L/w). Cases without an "admission" field are v2 exports and
are replayed with the legacy fractional rule.

Written from the law specification in docs/research/QIM_STRUCTURAL_AUDIT_20261201.md, not
translated from the Rust implementation. Standard library only. It replays the randomized
small-network cases exported by the ignored Rust test `qim_export_reference_cases` and
compares every crossing event (atom id, from cell, to cell or sink, service start, end).

usage: python3 -I tools/research/qim_reference.py CASES_JSON [TOLERANCE_S]
exit status 0 iff every event of every case agrees (ids/cells exact, times within tolerance).
"""
import json
import math
import sys

SINK = -1


def characteristic(v0, target, dt, tau, acc, brake):
    """Finite-response speed law: bounded acceleration, then first-order relaxation."""
    difference = target - v0
    limit = acc if difference >= 0.0 else brake
    acceleration = limit if difference >= 0.0 else -limit
    saturated = max((abs(difference) - limit * tau) / limit, 0.0)
    first = min(dt, saturated)
    distance = v0 * first + 0.5 * acceleration * first * first
    speed = v0 + acceleration * first
    remain = dt - first
    if remain > 0.0:
        change = -math.expm1(-remain / tau)
        distance += target * remain + (speed - target) * tau * change
        speed += (target - speed) * change
    return distance, max(speed, 0.0)


def passage(d, v0, target, tau, acc, brake):
    """First time the finite-response trajectory covers distance d (bisection)."""
    if d == 0.0:
        return 0.0
    hi = max(d / max(v0, target, 1e-12), 1.0)
    for _ in range(256):
        if characteristic(v0, target, hi, tau, acc, brake)[0] >= d:
            break
        hi *= 2.0
    else:
        raise ArithmeticError("passage bracket exhausted")
    lo = 0.0
    for _ in range(100):
        mid = (lo + hi) / 2.0
        if characteristic(v0, target, mid, tau, acc, brake)[0] >= d:
            hi = mid
        else:
            lo = mid
    return hi


class Case:
    def __init__(self, c):
        self.c = c
        self.dt = c["dt"]
        self.groups = c["groups"]
        self.classes = c["classes"]
        self.signals = c["signals"]
        self.paths = c["paths"]
        self.routes = c["routes"]
        self.incoming = c["incoming"]
        self.n = len(self.groups)
        self.whole = c.get("admission", "fractional-v2-legacy") == "whole-footprint"
        self.law = c.get("law", "spatial-queue-finite-response")
        self.wave = c.get("wave_speed", 5.0)
        self.waves = self.law.startswith("kinematic-wave")
        self.point = self.law.startswith("point-queue")

    def storage(self, i):
        return math.inf if self.point else self.groups[i][4]

    def path(self, tag):
        return self.paths[self.routes[tag][0]]

    def klass(self, tag):
        return self.routes[tag][1]

    def footprint(self, tag):
        return self.classes[self.klass(tag)][12]

    def dest(self, atom):
        p = self.path(atom["tag"])
        return p[atom["offset"] + 1] if atom["offset"] + 1 < len(p) else None

    def green(self, i, time):
        sig = self.signals[i]
        if sig is None:
            return True
        cycle, green, offset = sig
        return math.fmod(math.fmod(time - offset, cycle) + cycle, cycle) < green

    def free_speed(self, i, k):
        return min(self.classes[k][0], self.groups[i][1])

    def traversal(self, i, k, v0):
        c = self.classes[k]
        return passage(self.groups[i][0], max(v0, 0.0), self.free_speed(i, k), c[1], c[2], c[3])

    def allocate(self, beta, send, receive):
        """Progressive filling: raise every active source at its weight until it reaches
        its send capacity or a receiving cell it feeds saturates."""
        heads = sorted(beta)
        q = {i: 0.0 for i in heads}
        w = {i: self.groups[i][5] for i in heads}
        active = [i for i in heads if send[i] > 0.0]
        while active:
            bound = min((send[i] - q[i]) / w[i] for i in active)
            for j in sorted(receive):
                supply = receive[j]
                slope = math.fsum(beta[i].get(j, 0.0) * w[i] for i in active)
                if slope > 0.0:
                    used = math.fsum(beta[i].get(j, 0.0) * q[i] for i in heads)
                    bound = min(bound, max(supply - used, 0.0) / slope)
            step = max(bound, 0.0)
            for i in active:
                q[i] += step * w[i]
            saturated = [
                j for j in sorted(receive)
                if receive[j] - math.fsum(beta[i].get(j, 0.0) * q[i] for i in heads) <= 1e-12 * max(receive[j], 1.0)
            ]
            before = len(active)
            active = [
                i for i in active
                if send[i] - q[i] > 1e-12 * max(send[i], 1.0) and not any(beta[i].get(j, 0.0) > 0.0 for j in saturated)
            ]
            if len(active) == before:
                raise ArithmeticError("allocation stalled")
        return q

    def run(self):
        dt, n = self.dt, self.n
        queue = [[] for _ in range(n)]
        pending = [[] for _ in range(n)]
        credit = [0.0] * n
        head_start = [None] * n
        pcredit = [0.0] * n
        hclaim = [False] * n
        pclaim = [False] * n
        debt = [0.0] * n
        debt_to = [None] * n
        holes = [[] for _ in range(n)]
        offers_by_t = {}
        for t, ident, tag in self.c["offers"]:
            offers_by_t.setdefault(t, []).append({"id": ident, "tag": tag, "offset": 0, "target": t})
        events = []
        t = 0.0
        for _ in range(self.c["steps"]):
            end = t + dt
            for a in offers_by_t.get(t, []):
                pending[self.path(a["tag"])[0]].append(dict(a))
            free = [self.groups[i][2] * dt for i in range(n)]
            if self.waves:
                for i in range(n):
                    while holes[i] and holes[i][0][0] <= end + 1e-9:
                        holes[i].pop(0)
            reserved = [0.0] * n
            for i in range(n):
                if queue[i]:
                    j = self.dest(queue[i][0])
                    if self.whole:
                        if hclaim[i] and j is not None:
                            reserved[j] += self.footprint(queue[i][0]["tag"])
                    elif credit[i] > 0.0 and j is not None:
                        reserved[j] += credit[i] * self.footprint(queue[i][0]["tag"])
            for i in range(n):
                if pending[i]:
                    if self.whole:
                        if pclaim[i]:
                            reserved[i] += self.footprint(pending[i][0]["tag"])
                    elif pcredit[i] > 0.0:
                        reserved[i] += pcredit[i] * self.footprint(pending[i][0]["tag"])
            space = [max(self.storage(i) - math.fsum(self.footprint(a["tag"]) for a in queue[i]) - reserved[i]
                         - (math.fsum(h[1] for h in holes[i]) if self.waves else 0.0), 0.0) for i in range(n)]
            ready = []
            for i in range(n):
                r = []
                for a in queue[i]:
                    off = a["target"] - t
                    if off <= dt + 1e-10:
                        r.append(max(off, 0.0))
                    else:
                        break
                ready.append(r)
            pos = [0] * n
            incoming = [[] for _ in range(n)]
            mid_t = t + dt / 2.0
            for inc in (self.incoming if self.whole else []):
                # qim-road-v3 passage convention (Vickrey / LTM): a ready head crosses at once
                # when its approach is free, its stop line is green, the receiving budget of its
                # next cell is not exhausted and that cell holds its whole footprint; the approach
                # then owes one vehicle of service at the allocated rate.
                cursor = 0.0
                while True:
                    cands = []
                    for i in inc:
                        p = pos[i]
                        if debt[i] > 0.0 or p >= len(queue[i]) or p >= len(ready[i]):
                            continue
                        if ready[i][p] <= cursor:
                            cands.append((ready[i][p], i))
                    for r, i in sorted(cands):
                        if not (self.groups[i][3] * (1.0 if self.green(i, mid_t) else 0.0) > 0.0):
                            continue
                        a = queue[i][pos[i]]
                        j = self.dest(a)
                        fp = self.footprint(a["tag"])
                        if j is not None:
                            if not (free[j] > 1e-13) or space[j] + 1e-9 < fp:
                                continue
                            space[j] = max(space[j] - fp, 0.0)
                        cross = t + cursor
                        pos[i] += 1
                        debt[i] = 1.0
                        debt_to[i] = n if j is None else j
                        if self.waves:
                            holes[i].append((cross + self.groups[i][0] / self.wave, fp))
                        events.append((a["id"], i, SINK if j is None else j, cross, cross))
                        if j is not None:
                            k = self.klass(a["tag"])
                            waited = cross - a["target"] > 2.0
                            b = dict(a)
                            b["offset"] += 1
                            b["enter"] = cross
                            incoming[j].append((b, 0.0 if waited else self.free_speed(i, k)))
                    beta, future = {}, []
                    for i in inc:
                        if debt[i] > 0.0:
                            beta[i] = {debt_to[i]: 1.0}
                        else:
                            p = pos[i]
                            if p < len(queue[i]) and p < len(ready[i]) and cursor < ready[i][p] < dt:
                                future.append(ready[i][p])
                    send = {i: self.groups[i][3] * (1.0 if self.green(i, mid_t) else 0.0) for i in beta}
                    receive = {}
                    for i in sorted(beta):
                        for j in beta[i]:
                            if j < n:
                                receive[j] = self.groups[j][2] if free[j] > 1e-13 else 0.0
                    q = self.allocate(beta, send, receive) if beta else {}
                    rates = {i: r for i, r in q.items() if r > 0.0}
                    if not rates:
                        if not future:
                            break
                        cursor = min(future)
                        continue
                    dr = {j: math.fsum(beta[i].get(j, 0.0) * rates[i] for i in sorted(rates)) for j in sorted(receive)}
                    h = dt - cursor
                    for x in future:
                        rem = x - cursor
                        if 0.0 < rem < h:
                            h = rem
                    binding = None
                    for i in sorted(rates):
                        lim = debt[i] / rates[i]
                        if lim < h:
                            h, binding = lim, i
                    for j in sorted(dr):
                        if dr[j] > 0.0 and free[j] / dr[j] < h:
                            h, binding = free[j] / dr[j], None
                    h = max(h, 0.0)
                    for j in sorted(dr):
                        free[j] = max(free[j] - dr[j] * h, 0.0)
                    for i in sorted(rates):
                        left = debt[i] - rates[i] * h
                        if binding == i or left <= 1e-14 * max(debt[i], 1.0):
                            debt[i], debt_to[i] = 0.0, None
                        else:
                            debt[i] = left
                    cursor += h
                    if cursor >= dt:
                        break
            for inc in ([] if self.whole else self.incoming):
                cursor = 0.0
                while cursor < dt:
                    heads, beta, beta_space, future, cands = {}, {}, {}, [], []
                    mid_t = t + dt / 2.0
                    for i in inc:
                        p = pos[i]
                        if p >= len(queue[i]) or p >= len(ready[i]):
                            continue
                        r = ready[i][p]
                        if r > cursor:
                            if r < dt:
                                future.append(r)
                            continue
                        cands.append((r, i))
                    newclaim = []
                    if self.whole:
                        tentative = {}
                        for r, i in sorted(cands):
                            a = queue[i][pos[i]]
                            j = self.dest(a)
                            j = n if j is None else j
                            if j < n and not hclaim[i]:
                                if not (self.groups[i][3] * (1.0 if self.green(i, mid_t) else 0.0) > 0.0):
                                    continue
                                fp = self.footprint(a["tag"])
                                rem = tentative.setdefault(j, space[j])
                                if rem + 1e-9 < fp:
                                    continue
                                tentative[j] = rem - fp
                                newclaim.append((i, j, fp))
                            heads[i] = 1.0 - credit[i]
                            beta[i] = {j: 1.0}
                    else:
                        for r, i in cands:
                            a = queue[i][pos[i]]
                            j = self.dest(a)
                            j = n if j is None else j
                            heads[i] = 1.0 - credit[i]
                            beta[i] = {j: 1.0}
                            beta_space[i] = {j: self.footprint(a["tag"])}
                    send = {i: self.groups[i][3] * (1.0 if self.green(i, mid_t) else 0.0) for i in heads}
                    receive = {}
                    for i in sorted(beta):
                        for j in beta[i]:
                            if j < n:
                                receive[j] = self.groups[j][2] if (free[j] > 1e-13 and (self.whole or space[j] > 1e-13)) else 0.0
                    q = self.allocate(beta, send, receive) if heads else {}
                    rates = {i: r for i, r in q.items() if r > 0.0}
                    for i, j, fp in newclaim:
                        if i in rates:
                            space[j] = max(space[j] - fp, 0.0)
                            hclaim[i] = True
                    if not rates:
                        if not future:
                            break
                        cursor = min(future)
                        continue
                    dr = {j: math.fsum(beta[i].get(j, 0.0) * rates[i] for i in sorted(rates)) for j in sorted(receive)}
                    sr = {} if self.whole else {j: math.fsum(beta_space[i].get(j, 0.0) * rates[i] for i in sorted(rates)) for j in sorted(receive)}
                    h = dt - cursor
                    for x in future:
                        rem = x - cursor
                        if 0.0 < rem < h:
                            h = rem
                    binding = None
                    for i in sorted(rates):
                        limit = heads[i] / rates[i]
                        if limit < h:
                            h, binding = limit, i
                    for j in sorted(dr):
                        if dr[j] > 0.0 and free[j] / dr[j] < h:
                            h, binding = free[j] / dr[j], None
                    for j in sorted(sr):
                        if sr[j] > 0.0 and space[j] / sr[j] < h:
                            h, binding = space[j] / sr[j], None
                    h = max(h, 0.0)
                    start, stop = t + cursor, t + cursor + h
                    for j in sorted(dr):
                        free[j] = max(free[j] - dr[j] * h, 0.0)
                    for j in sorted(sr):
                        space[j] = max(space[j] - sr[j] * h, 0.0)
                    for i in sorted(rates):
                        if head_start[i] is None:
                            head_start[i] = start
                        remaining, served = heads[i], rates[i] * h
                        if not (binding == i or remaining - served <= 1e-14 * max(remaining, 1.0)):
                            credit[i] += served
                            continue
                        a = queue[i][pos[i]]
                        ready_i = ready[i][pos[i]]
                        svc_start = head_start[i]
                        head_start[i] = None
                        credit[i] = 0.0
                        hclaim[i] = False
                        pos[i] += 1
                        if self.waves:
                            holes[i].append((stop + self.groups[i][0] / self.wave, self.footprint(a["tag"])))
                        j = self.dest(a)
                        events.append((a["id"], i, SINK if j is None else j, svc_start, stop))
                        if j is not None:
                            k = self.klass(a["tag"])
                            waited = svc_start - a["target"] > 2.0
                            b = dict(a)
                            b["offset"] += 1
                            b["enter"] = stop
                            incoming[j].append((b, 0.0 if waited else self.free_speed(i, k)))
                    cursor += h
            for i in range(n):
                del queue[i][: pos[i]]
                if not queue[i]:
                    credit[i], head_start[i] = 0.0, None
                    hclaim[i] = False
            for i in range(n):
                while pending[i]:
                    a = pending[i][0]
                    fp = self.footprint(a["tag"])
                    if self.whole:
                        if not pclaim[i]:
                            if space[i] + 1e-9 < fp:
                                break
                            space[i] = max(space[i] - fp, 0.0)
                            pclaim[i] = True
                        need = 1.0 - pcredit[i]
                        possible = max(free[i], 0.0)
                        if possible + 1e-14 >= need:
                            free[i] = max(free[i] - need, 0.0)
                            pcredit[i] = 0.0
                            pclaim[i] = False
                            pending[i].pop(0)
                            a["enter"] = end
                            incoming[i].append((a, self.classes[self.klass(a["tag"])][11]))
                            continue
                        pcredit[i] += possible
                        free[i] = max(free[i] - possible, 0.0)
                        break
                    possible = min(free[i], space[i] / fp) if (free[i] > 0.0 and space[i] > 0.0) else 0.0
                    need = 1.0 - pcredit[i]
                    if possible + 1e-14 >= need:
                        free[i] = max(free[i] - need, 0.0)
                        space[i] = max(space[i] - need * fp, 0.0)
                        pcredit[i] = 0.0
                        pending[i].pop(0)
                        a["enter"] = end
                        incoming[i].append((a, self.classes[self.klass(a["tag"])][11]))
                    else:
                        pcredit[i] += possible
                        free[i] = max(free[i] - possible, 0.0)
                        space[i] = max(space[i] - possible * fp, 0.0)
                        break
            for i in range(n):
                if not incoming[i]:
                    continue
                last = queue[i][-1]["target"] if queue[i] else -math.inf
                for a, v0 in sorted(incoming[i], key=lambda r: r[0]["enter"]):
                    tt = max(a["enter"] + self.traversal(i, self.klass(a["tag"]), v0), last)
                    a["target"] = tt
                    last = tt
                    queue[i].append(a)
            t = end
        return events


def main():
    path = sys.argv[1]
    tol = float(sys.argv[2]) if len(sys.argv) > 2 else 1e-9
    cases = json.load(open(path))
    total, worst, failures, bitwise = 0, 0.0, 0, 0
    for c in cases:
        ref = Case(c).run()
        rust = [tuple(e) for e in c["events"]]
        if len(ref) != len(rust):
            print(f"case {c['case']}: event count reference {len(ref)} vs rust {len(rust)}")
            failures += 1
            continue
        for a, b in zip(ref, rust):
            total += 1
            if a[:3] != tuple(b[:3]):
                print(f"case {c['case']}: identity mismatch {a} vs {b}")
                failures += 1
                break
            d = max(abs(a[3] - b[3]), abs(a[4] - b[4]))
            worst = max(worst, d)
            bitwise += int(a[3] == b[3] and a[4] == b[4])
            if d > tol:
                print(f"case {c['case']}: time mismatch {a} vs {b}")
                failures += 1
                break
    print(json.dumps({"cases": len(cases), "events": total, "bitwise_equal_events": bitwise,
                      "max_abs_time_difference_s": worst, "tolerance_s": tol, "failures": failures}))
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
