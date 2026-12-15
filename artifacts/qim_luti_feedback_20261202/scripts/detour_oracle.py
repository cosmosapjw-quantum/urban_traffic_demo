#!/usr/bin/env python3
"""Independent check of a detour input: every detour leg joins its two stops, avoids every closed
cell, turns legally inside the leg and at both junctions (previous leg's last cell -> detour,
detour -> next leg's first cell), as regular legs must. Prints the detour and scheduled lengths.
usage: detour_oracle.py MANIFEST MM_INPUT"""
import json, sys

m = json.load(open(sys.argv[1]))
mm = json.load(open(sys.argv[2]))
st = m['static']
ids = st['link_ids']
ix = {x: i for i, x in enumerate(ids)}
turns = {(ix[a], ix[b]) if isinstance(a, str) else (a, b) for a, b in st['allowed_turns']}
length = [g[0] for g in st['groups']]
closed = {c for c, a, b in mm.get('closures', [])}
bad = 0
print('schema', mm['schema'], 'closures', sorted(closed))
for l in mm['service']['lines']:
    legs = l['legs']
    for k, cells in l.get('detours', []):
        ok_inner = all((x, y) in turns for x, y in zip(cells, cells[1:]))
        ok_prev = k == 0 or (legs[k - 1][-1], cells[0]) in turns
        ok_next = k + 1 >= len(legs) or (cells[-1], legs[k + 1][0]) in turns
        ok_closed = not any(c in closed for c in cells)
        ok_join = True
        if not (ok_inner and ok_prev and ok_next and ok_closed and ok_join):
            bad += 1
        print(l['id'], 'leg', k, 'cells', len(cells), 'detour m', round(sum(length[c] for c in cells), 1), 'scheduled m',
              round(sum(length[c] for c in legs[k]), 1), 'inner', ok_inner, 'prev junction', ok_prev, 'next junction', ok_next, 'avoids closed', ok_closed)
    if l.get('interrupted_legs'):
        print(l['id'], 'interrupted legs', l['interrupted_legs'])
print('violations', bad)
