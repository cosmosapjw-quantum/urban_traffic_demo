#!/usr/bin/env python3
"""Derive Valley manifests with a second river crossing (experiment D2 and its controls).

V1 definition (src/metroflow/v1/scenarios.py, city10k_bypass; docs/v1/c02/DAY_SCENARIOS_KO.md): the
bypass is a real additional directed legal section, local class, one lane, between the two sides
joined by the existing connector, keeping every request. In the V1 fixture it is a second
connection into the destination side. Valley has two bridges (g10 and g34, 24 columns apart); the
through-link bottleneck (cell 44) is the first link after the g10 bridge, and its queue stands on
the bridge (cell 44 is receive-limited by the same factor). A bypass branching at the bridge head
(make_bypass_manifests.py, experiment D) is downstream of the queue's tail.

Second crossing: a one-lane local bridge g9:20 -> g9:22, one block west of the arterial bridge,
northbound like the bottleneck. Length = the arterial bridge's length (290.4 m, same river span;
node coordinates are not in the manifest), speed, receiving and sending rate and node weight of
the local link s:g10:22>g9:22|0 (cell 48), storage = length x one lane. Turns into it: every link
ending at g9:20; turns out of it: every link leaving g9:22. It is an approach of node g9:22.
Because the original router routes by free time on the executed map, trips for which the new
crossing is shorter at free flow use it with fixed routes too (V1 semantics). Changed fields:
link_ids, groups, signals, route_arcs, route_costs, allowed_turns, incoming, identity.
Recorded in manifests/CROSSING_DERIVATION.json."""
import hashlib
import json

OLD = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests'
BASE = '/home/cosmosapjw/metroflow_qim_routing_20261202/artifacts/akm3_k11_original_preflight_20261130/manifests'
OUT = '/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests'
CID = 'b:g9:20>g9:22|0'
SRC = [
    ('crossing2', '10', f'{BASE}/valley_weekday_s7.dt10.json'),
    ('crossing2', '5', f'{OLD}/valley_weekday_s7.dt5.json'),
    ('bottleneck_thru10_crossing2', '10', f'{OLD}/valley_weekday_s7.bottleneck_thru10.dt10.json'),
    ('bottleneck_thru10_crossing2', '5', f'{OLD}/valley_weekday_s7.bottleneck_thru10.dt5.json'),
]
rows = []
for variant, dt, src in SRC:
    raw = open(src, 'rb').read()
    d = json.loads(raw)
    s = d['static']
    L = s['link_ids']
    idx = {l: i for i, l in enumerate(L)}
    assert CID not in idx
    arcs = {a[0]: (a[1], a[2]) for a in s['route_arcs']}
    c0, c48 = idx['b:g10:20>g10:22|0'], idx['s:g10:22>g9:22|0']
    assert arcs[L[c0]] == ('g10:20', 'g10:22') and arcs[L[c48]][1] == 'g9:22'
    g0, g48 = s['groups'][c0], s['groups'][c48]
    length = g0[0]
    row = [length, g48[1], g48[2], g48[3], length * 1.0, g48[5]]
    n = len(L)
    into = [l for l, (a, b) in arcs.items() if b == 'g9:20']
    out = [l for l, (a, b) in arcs.items() if a == 'g9:22']
    s['link_ids'].append(CID)
    s['groups'].append(row)
    s['signals'].append(None)
    s['route_arcs'].append([CID, 'g9:20', 'g9:22'])
    s['route_costs'].append([CID, length / g48[1]])
    for a in into:
        s['allowed_turns'].append([a, CID])
    for b in out:
        s['allowed_turns'].append([CID, b])
    heads_g922 = [idx[l] for l, (a, b) in arcs.items() if b == 'g9:22']
    lists = [k for k, lst in enumerate(s['incoming']) if any(c in lst for c in heads_g922)]
    assert len(lists) == 1
    s['incoming'][lists[0]].append(n)
    old = s['identity']
    s['identity'] = hashlib.sha256((old + ':bypass=' + CID).encode()).hexdigest()
    out_path = f'{OUT}/valley_weekday_s7.{variant}.dt{dt}.json'
    data = json.dumps(d, separators=(',', ':')).encode()
    open(out_path, 'wb').write(data)
    rows.append({'variant': variant, 'dt': float(dt), 'source': src, 'source_sha256': hashlib.sha256(raw).hexdigest(),
                 'output': out_path, 'output_sha256': hashlib.sha256(data).hexdigest(), 'crossing_link': CID, 'crossing_cell': n,
                 'group_row': row, 'free_time_s': length / g48[1], 'turns_in': into, 'turns_out': out, 'incoming_node_list': lists[0],
                 'changed_fields': ['link_ids', 'groups', 'signals', 'route_arcs', 'route_costs', 'allowed_turns', 'incoming', 'identity'],
                 'old_identity': old, 'new_identity': s['identity']})
json.dump(rows, open(f'{OUT}/CROSSING_DERIVATION.json', 'w'), indent=1)
print(json.dumps([(r['variant'], r['dt'], r['crossing_cell'], round(r['free_time_s'], 2), r['turns_in'], r['turns_out']) for r in rows]))
