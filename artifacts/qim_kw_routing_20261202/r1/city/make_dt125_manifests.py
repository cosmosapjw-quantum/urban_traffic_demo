#!/usr/bin/env python3
"""Derive dt = 1.25 s manifests of the through-link bottleneck variants (thru10, thru20) from the
unchanged dt = 10 s bottleneck manifests of the previous round. Only static.step_s changes;
static.identity becomes sha256(old identity + ':step_s=1.25'), as in make_step_manifests.py of the
previous round. The derivation is recorded in manifests/DERIVATION_DT125.json."""
import hashlib
import json
import os

OLD = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests'
OUT = '/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests'
os.makedirs(OUT, exist_ok=True)
rows = []
for v in ['thru10', 'thru20']:
    src = f'{OLD}/valley_weekday_s7.bottleneck_{v}.dt10.json'
    raw = open(src, 'rb').read()
    d = json.loads(raw)
    d['static']['step_s'] = 1.25
    old = d['static']['identity']
    d['static']['identity'] = hashlib.sha256((old + ':step_s=1.25').encode()).hexdigest()
    out = f'{OUT}/valley_weekday_s7.bottleneck_{v}.dt1.25.json'
    data = json.dumps(d, separators=(',', ':')).encode()
    open(out, 'wb').write(data)
    rows.append({'variant': v, 'dt': 1.25, 'source': src, 'source_sha256': hashlib.sha256(raw).hexdigest(),
                 'output': out, 'output_sha256': hashlib.sha256(data).hexdigest(),
                 'changed_fields': ['static.step_s', 'static.identity'], 'old_identity': old,
                 'new_identity': d['static']['identity']})
json.dump(rows, open(f'{OUT}/DERIVATION_DT125.json', 'w'), indent=1)
print(json.dumps([(r['variant'], r['output_sha256'][:12]) for r in rows]))
