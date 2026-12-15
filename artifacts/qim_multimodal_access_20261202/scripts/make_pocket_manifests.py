#!/usr/bin/env python3
"""Turn-pocket control for the bridge-head bypass (experiment D of the routing round), geometry B.

The northbound g10 bridge (cell 0, b:g10:20>g10:22|0) is one FIFO lane group, so vehicles bound for
the bridge-head bypass (s:g10:22>g10:24|0) queue behind vehicles bound for the bottleneck (cell 44).
Here the last LP metres of the bridge become two parallel lane groups ending at the bridge head:
a main group (lanes - 1 lanes: every movement except the bypass) and a one-lane pocket (bypass
only). Capacity and storage are allocated from the existing lanes, never duplicated: the main group
gets (lanes - 1)/lanes and the pocket 1/lanes of the receiving and sending rates, storage = length
x lanes of each part; the upstream part keeps all lanes over length - LP. Cell 0 keeps its index
and id (now ending at the new node g10:22pk); the two groups are appended. Turns out of cell 0 move
to the main group, the turn into the bypass to the pocket; cell 0 turns into both groups. Windows,
calendar, demand and city identity are unchanged. Recorded in manifests/POCKET_DERIVATION.json."""
import hashlib, json

RTM = '/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests'
OUT = '/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202/manifests'
LP = 75.0
BRIDGE, BYPASS, NODE = 'b:g10:20>g10:22|0', 's:g10:22>g10:24|0', 'g10:22pk'
MAIN, POCKET = 'b:g10:22pk>g10:22|0', 'b:g10:22pk>g10:22|0pocket'
rows = []
for variant, src in [('bottleneck_thru10_bypass_pocket', f'{RTM}/valley_weekday_s7.bottleneck_thru10_bypass.dt5.json'),
                     ('bypass_pocket', f'{RTM}/valley_weekday_s7.bypass.dt5.json')]:
    raw = open(src, 'rb').read()
    d = json.loads(raw)
    s = d['static']
    L = s['link_ids']
    idx = {l: i for i, l in enumerate(L)}
    c0, cb = idx[BRIDGE], idx[BYPASS]
    arcs = {a[0]: (a[1], a[2]) for a in s['route_arcs']}
    assert c0 == 0 and arcs[BRIDGE] == ('g10:20', 'g10:22') and arcs[BYPASS][0] == 'g10:22'
    g = s['groups'][c0]
    length, speed, recv, send, storage, prio = g[:6]
    lanes = round(storage / length)
    assert lanes >= 2 and abs(storage - lanes * length) < 1e-6 and LP < length / 2
    n = len(L)
    up = [length - LP, speed, recv, send, (length - LP) * lanes, prio] + list(g[6:])
    main = [LP, speed, recv * (lanes - 1) / lanes, send * (lanes - 1) / lanes, LP * (lanes - 1), prio] + list(g[6:])
    pocket = [LP, speed, recv / lanes, send / lanes, LP * 1.0, prio] + list(g[6:])
    s['groups'][c0] = up
    s['link_ids'] += [MAIN, POCKET]
    s['groups'] += [main, pocket]
    s['signals'] += [None, None]
    for a in s['route_arcs']:
        if a[0] == BRIDGE:
            a[2] = NODE
    s['route_arcs'] += [[MAIN, NODE, 'g10:22'], [POCKET, NODE, 'g10:22']]
    for c in s['route_costs']:
        if c[0] == BRIDGE:
            c[1] = (length - LP) / speed
    s['route_costs'] += [[MAIN, LP / speed], [POCKET, LP / speed]]
    turns = []
    for a, b in s['allowed_turns']:
        if a == BRIDGE:
            turns.append([POCKET, b] if b == BYPASS else [MAIN, b])
        else:
            turns.append([a, b])
    turns += [[BRIDGE, MAIN], [BRIDGE, POCKET]]
    s['allowed_turns'] = turns
    # Fixed corridor routes (the manifest's bus corridors) cross the new node too: insert the main
    # group (the pocket before the bypass) after the bridge; a route ending on the bridge gets the
    # main group so that it still ends at the bridge head (fix of the first derivation, which left
    # these routes jumping from cell 0 to the next link).
    fixed = 0
    for rr in s['corridor_routes']:
        links = rr[1]
        new = []
        for k, l in enumerate(links):
            new.append(l)
            if l == BRIDGE:
                nxt = links[k + 1] if k + 1 < len(links) else None
                new.append(POCKET if nxt == BYPASS else MAIN)
                fixed += 1
        rr[1] = new
    assert all(not (a == BRIDGE and b not in (MAIN, POCKET)) for _, ls in s['corridor_routes'] for a, b in zip(ls, ls[1:]))
    head = [k for k, lst in enumerate(s['incoming']) if c0 in lst]
    assert len(head) == 1
    s['incoming'][head[0]] = [x for x in s['incoming'][head[0]] if x != c0] + [n, n + 1]
    s['incoming'].append([c0])
    old = s['identity']
    s['identity'] = hashlib.sha256((old + f':pocket={POCKET}:LP={LP}:corridors').encode()).hexdigest()
    out = f'{OUT}/valley_weekday_s7.{variant}.dt5.json'
    data = json.dumps(d, separators=(',', ':')).encode()
    open(out, 'wb').write(data)
    rows.append({'variant': variant, 'source': src, 'source_sha256': hashlib.sha256(raw).hexdigest(), 'output': out,
                 'output_sha256': hashlib.sha256(data).hexdigest(), 'pocket_length_m': LP, 'bridge_lanes': lanes,
                 'groups': {'upstream(cell 0)': up, 'main': main, 'pocket': pocket}, 'cells': {'main': n, 'pocket': n + 1},
                 'corridor_route_insertions': fixed,
                 'old_identity': old, 'new_identity': s['identity']})
json.dump(rows, open(f'{OUT}/POCKET_DERIVATION.json', 'w'), indent=1)
print(json.dumps([(r['variant'], r['bridge_lanes'], r['cells'], r['output_sha256'][:12]) for r in rows]))
