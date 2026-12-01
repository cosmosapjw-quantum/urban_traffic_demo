#!/usr/bin/env python3
"""Check that the bypass is reachable in the routing graph of the derived manifest and find the
paths of affected trips with the bottleneck link made expensive (stdlib Dijkstra over links)."""
import csv
import heapq
import json
import sys

M = sys.argv[1]
TRIPS = sys.argv[2]
s = json.load(open(M))['static']
L = s['link_ids']
idx = {l: i for i, l in enumerate(L)}
cost = {l: c for l, c in s['route_costs']}
succ = {}
for a, b in s['allowed_turns']:
    succ.setdefault(idx[a], []).append(idx[b])
free = [cost[l] for l in L]
print('turns into bypass', [L[a] for a, b in ((idx[x], idx[y]) for x, y in s['allowed_turns']) if b == len(L) - 1])
print('turns out of bypass', [L[b] for a, b in ((idx[x], idx[y]) for x, y in s['allowed_turns']) if a == len(L) - 1])


def dijkstra(c, start, target):
    dist = {start: c[start]}
    pred = {start: None}
    h = [(c[start], start)]
    done = set()
    while h:
        d, u = heapq.heappop(h)
        if u in done:
            continue
        done.add(u)
        if u == target:
            p = [u]
            while pred[p[-1]] is not None:
                p.append(pred[p[-1]])
            return d, p[::-1]
        for v in succ.get(u, []):
            nd = d + c[v]
            if v not in dist or nd < dist[v]:
                dist[v] = nd
                pred[v] = u
                heapq.heappush(h, (nd, v))
    return None, None


rows = [r for r in csv.DictReader(open(TRIPS)) if int(r['orig_mask']) & 1 and r['mode'] == '0']
c2 = list(free)
c2[44] += 300.0
used = 0
for r in rows[:300]:
    o, d = int(r['first_cell']), int(r['last_cell'])
    d0, p0 = dijkstra(free, o, d)
    d1, p1 = dijkstra(c2, o, d)
    if p1 and len(L) - 1 in p1:
        used += 1
print('affected sample', min(300, len(rows)), 'bypass on best path with cell 44 + 300 s:', used)
o, d = int(rows[0]['first_cell']), int(rows[0]['last_cell'])
print('example', o, d, dijkstra(free, o, d), dijkstra(c2, o, d))
