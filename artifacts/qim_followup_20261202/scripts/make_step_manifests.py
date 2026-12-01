#!/usr/bin/env python3
"""Derive step-refined manifests (dt = 5 s and 2.5 s) from the unchanged dt = 10 s manifests.

Only static.step_s changes; static.identity is replaced by sha256(old identity + ':step_s=' + dt)
so that a derived manifest is never mistaken for an original one. The derivation is recorded
in manifests/DERIVATION.json with input and output SHA-256.
"""
import hashlib
import json
import os
import sys

WT = '/home/cosmosapjw/metroflow_qim_followup_20261202'
SRC = WT + '/artifacts/akm3_k11_original_preflight_20261130/manifests'
OUT = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests'
os.makedirs(OUT, exist_ok=True)
rows = []
for case in ['valley_weekday_s7', 'river_weekday_s17', 'coastal_weekend_s41']:
    src = f'{SRC}/{case}.dt10.json'
    raw = open(src, 'rb').read()
    m = json.loads(raw)
    for dt in ['5', '2.5']:
        d = json.loads(raw)
        d['static']['step_s'] = float(dt)
        old = d['static']['identity']
        d['static']['identity'] = hashlib.sha256((old + ':step_s=' + dt).encode()).hexdigest()
        out = f'{OUT}/{case}.dt{dt}.json'
        data = json.dumps(d, separators=(',', ':')).encode()
        open(out, 'wb').write(data)
        rows.append({'case': case, 'dt': float(dt), 'source': src, 'source_sha256': hashlib.sha256(raw).hexdigest(),
                     'output': out, 'output_sha256': hashlib.sha256(data).hexdigest(),
                     'changed_fields': ['static.step_s', 'static.identity'], 'old_identity': old,
                     'new_identity': d['static']['identity']})
json.dump(rows, open(f'{OUT}/DERIVATION.json', 'w'), indent=1)
print(json.dumps([(r['case'], r['dt'], r['output_sha256'][:12]) for r in rows]))
