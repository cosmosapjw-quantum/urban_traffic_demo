#!/usr/bin/env python3
"""Derive Valley manifests with a bypass section (experiment D and its no-bottleneck control).

Definition reused from the V1 scenario fixture (src/metroflow/v1/scenarios.py, city10k_bypass;
docs/v1/c02/DAY_SCENARIOS_KO.md): a bypass is a real additional directed legal section between two
existing nodes, local class, one lane, that keeps every request (same calendar, same demand).

Valley geometry. The through-link bottleneck is cell 44 = s:g10:22>g10:23|0 (arterial, 136.9 m,
two lanes), the first link after the bridge head g10:22 on the northbound arterial g10:22 -> g10:23
-> g10:24. The bypass is a one-lane local road from the bridge head g10:22 to the next arterial
junction g10:24, parallel to the arterial: length = arterial distance between the two nodes
(cell 44 + cell 50 = 284.2 m; node coordinates are not in the manifest), speed, receiving and
sending rate and node weight of the local link s:g10:22>g11:22|0 leaving the same node (cell 46),
storage = length x one lane. Its free time (35.5 s) exceeds the arterial's (18.4 s), so the
free-time legal routes of the original router do not use it; only dynamic route choice can.
Turns into the bypass: every approach allowed to turn into cell 44; turns out of it: every
movement allowed from cell 50 (the arterial arriving at g10:24). It is an approach of node g10:24.
Changed fields: link_ids, groups, signals, route_arcs, route_costs, allowed_turns, incoming,
identity (sha256(old identity + ':bypass=' + link id)). Windows, calendar, demand, city_identity
and schedule_identity are unchanged; the derivation is recorded in manifests/BYPASS_DERIVATION.json.
"""
import hashlib
import json
import os

OLD = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests'
BASE = '/home/cosmosapjw/metroflow_qim_routing_20261202/artifacts/akm3_k11_original_preflight_20261130/manifests'
OUT = '/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests'
os.makedirs(OUT, exist_ok=True)
BID = 's:g10:22>g10:24|0'
SRC = [
    ('bypass', '10', f'{BASE}/valley_weekday_s7.dt10.json'),
    ('bypass', '5', f'{OLD}/valley_weekday_s7.dt5.json'),
    ('bottleneck_thru10_bypass', '10', f'{OLD}/valley_weekday_s7.bottleneck_thru10.dt10.json'),
    ('bottleneck_thru10_bypass', '5', f'{OLD}/valley_weekday_s7.bottleneck_thru10.dt5.json'),
]
rows = []
for variant, dt, src in SRC:
    raw = open(src, 'rb').read()
    d = json.loads(raw)
    s = d['static']
    L = s['link_ids']
    idx = {l: i for i, l in enumerate(L)}
    if BID in idx:
        raise SystemExit('bypass link already present')
    arcs = {a[0]: (a[1], a[2]) for a in s['route_arcs']}
    c44, c50, c46 = idx['s:g10:22>g10:23|0'], idx['s:g10:23>g10:24|0'], idx['s:g10:22>g11:22|0']
    assert arcs[L[c44]] == ('g10:22', 'g10:23') and arcs[L[c50]] == ('g10:23', 'g10:24') and arcs[L[c46]][0] == 'g10:22'
    g44, g50, g46 = s['groups'][c44], s['groups'][c50], s['groups'][c46]
    length = g44[0] + g50[0]
    row = [length, g46[1], g46[2], g46[3], length * 1.0, g46[5]]
    n = len(L)
    s['link_ids'].append(BID)
    s['groups'].append(row)
    s['signals'].append(None)
    s['route_arcs'].append([BID, 'g10:22', 'g10:24'])
    s['route_costs'].append([BID, length / g46[1]])
    into = [a for a, b in s['allowed_turns'] if b == L[c44]]
    out = [b for a, b in s['allowed_turns'] if a == L[c50]]
    for a in into:
        s['allowed_turns'].append([a, BID])
    for b in out:
        s['allowed_turns'].append([BID, b])
    node_lists = [k for k, lst in enumerate(s['incoming']) if c50 in lst]
    assert len(node_lists) == 1
    s['incoming'][node_lists[0]].append(n)
    old = s['identity']
    s['identity'] = hashlib.sha256((old + ':bypass=' + BID).encode()).hexdigest()
    out_path = f'{OUT}/valley_weekday_s7.{variant}.dt{dt}.json'
    data = json.dumps(d, separators=(',', ':')).encode()
    open(out_path, 'wb').write(data)
    rows.append({'variant': variant, 'dt': float(dt), 'source': src, 'source_sha256': hashlib.sha256(raw).hexdigest(),
                 'output': out_path, 'output_sha256': hashlib.sha256(data).hexdigest(), 'bypass_link': BID, 'bypass_cell': n,
                 'group_row': row, 'free_time_s': length / g46[1], 'arterial_free_time_s': L and (g44[0] / g44[1] + g50[0] / g50[1]),
                 'turns_in': into, 'turns_out': out, 'incoming_node_list': node_lists[0],
                 'changed_fields': ['link_ids', 'groups', 'signals', 'route_arcs', 'route_costs', 'allowed_turns', 'incoming', 'identity'],
                 'old_identity': old, 'new_identity': s['identity']})
json.dump(rows, open(f'{OUT}/BYPASS_DERIVATION.json', 'w'), indent=1)
print(json.dumps([(r['variant'], r['dt'], r['bypass_cell'], round(r['free_time_s'], 2), round(r['arterial_free_time_s'], 2), r['turns_in'], r['turns_out']) for r in rows]))
