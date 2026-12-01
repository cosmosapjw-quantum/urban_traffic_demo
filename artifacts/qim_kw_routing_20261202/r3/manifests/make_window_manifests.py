#!/usr/bin/env python3
"""Derived manifests for two route-choice checks on the Valley thru10 bottleneck (dt 10 s).

future50: an unannounced-in-effect reduced-capacity window (factor 0.3) on cell 50 during
  [50000, 60000) s. Route choice reads a reduced-capacity window only through the discharge rate
  in force, so every state before 50,000 s must equal the thru10 run's (no future information).
bridge_closure: the V1 'bridgeclosure' control applied to Valley: both directions of the bridge
  b:g10:20>g10:22 (cells 0 and 1) closed (factor 0) during [25200, 43200) s (07:00-12:00), on top
  of the unchanged base network (no thru10 window). Closures are announced schedule information;
  dynamic route choice waits them out or detours, fixed routes queue.
Only static.windows and static.identity change; recorded in manifests/WINDOW_DERIVATION.json."""
import hashlib
import json

OLD = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests'
BASE = '/home/cosmosapjw/metroflow_qim_routing_20261202/artifacts/akm3_k11_original_preflight_20261130/manifests'
OUT = '/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests'
rows = []
for name, src, add in [
    ('bottleneck_thru10_future50', f'{OLD}/valley_weekday_s7.bottleneck_thru10.dt10.json', [[50, 50000.0, 60000.0, 0.3]]),
    ('bridge_closure', f'{BASE}/valley_weekday_s7.dt10.json', [[0, 25200.0, 43200.0, 0.0], [1, 25200.0, 43200.0, 0.0]]),
]:
    raw = open(src, 'rb').read()
    d = json.loads(raw)
    s = d['static']
    if name == 'bridge_closure':
        assert s['link_ids'][0] == 'b:g10:20>g10:22|0' and s['link_ids'][1] == 'b:g10:20>g10:22|1'
    s['windows'] = s['windows'] + add
    old = s['identity']
    s['identity'] = hashlib.sha256((old + ':windows+' + json.dumps(add)).encode()).hexdigest()
    out = f'{OUT}/valley_weekday_s7.{name}.dt10.json'
    data = json.dumps(d, separators=(',', ':')).encode()
    open(out, 'wb').write(data)
    rows.append({'variant': name, 'source': src, 'source_sha256': hashlib.sha256(raw).hexdigest(), 'added_windows': add,
                 'output': out, 'output_sha256': hashlib.sha256(data).hexdigest(), 'old_identity': old, 'new_identity': s['identity']})
json.dump(rows, open(f'{OUT}/WINDOW_DERIVATION.json', 'w'), indent=1)
print(json.dumps([(r['variant'], r['output_sha256'][:12]) for r in rows]))
