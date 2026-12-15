#!/usr/bin/env python3
"""Derived manifest: the V1 'bridgeclosure' control on Valley at dt 5 s (the routing round derived the
dt 10 s version): both directions of the bridge b:g10:20>g10:22 (cells 0 and 1) closed (factor 0)
during [25200, 43200) s on the unchanged base network. Only static.windows and static.identity
change (same identity rule as the routing round); recorded in manifests/WINDOW_DERIVATION_DT5.json."""
import hashlib
import json

OLD = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests'
OUT = '/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202/manifests'
add = [[0, 25200.0, 43200.0, 0.0], [1, 25200.0, 43200.0, 0.0]]
src = f'{OLD}/valley_weekday_s7.dt5.json'
raw = open(src, 'rb').read()
d = json.loads(raw)
s = d['static']
assert s['link_ids'][0] == 'b:g10:20>g10:22|0' and s['link_ids'][1] == 'b:g10:20>g10:22|1'
s['windows'] = s['windows'] + add
old = s['identity']
s['identity'] = hashlib.sha256((old + ':windows+' + json.dumps(add)).encode()).hexdigest()
out = f'{OUT}/valley_weekday_s7.bridge_closure.dt5.json'
data = json.dumps(d, separators=(',', ':')).encode()
open(out, 'wb').write(data)
row = {'variant': 'bridge_closure', 'source': src, 'source_sha256': hashlib.sha256(raw).hexdigest(), 'added_windows': add,
       'output': out, 'output_sha256': hashlib.sha256(data).hexdigest(), 'old_identity': old, 'new_identity': s['identity']}
json.dump([row], open(f'{OUT}/WINDOW_DERIVATION_DT5.json', 'w'), indent=1)
print(row['output_sha256'][:12])
