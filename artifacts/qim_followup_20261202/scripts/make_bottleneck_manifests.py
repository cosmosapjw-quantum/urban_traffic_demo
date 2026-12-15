#!/usr/bin/env python3
"""G4: Valley bottleneck manifests derived from the unchanged dt = 10 s manifest.

The directed group s:g27:16>g27:17|0 (identified in docs/research/V03_VALLEY_POINT_QUEUE_20261126.md
as the group with the largest baseline queue delay) gets a capacity window: its receiving and
sending rates are multiplied by 0.1. Variant `allday`: [0, 86400) s, the earlier point-queue
study's intervention. Variant `peak`: [21600, 36000) s (06:00-10:00), then removed, for
recovery. Only static.windows and static.identity change; the derivation is recorded.
"""
import hashlib
import json

WT = '/home/cosmosapjw/metroflow_qim_followup_20261202'
SRC = WT + '/artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json'
OUT = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests'
LINK = 's:g27:16>g27:17|0'
raw = open(SRC, 'rb').read()
m = json.loads(raw)
idx = m['static']['link_ids'].index(LINK)
rows = []
for name, (a, b) in {'allday': (0.0, 86400.0), 'peak': (21600.0, 36000.0)}.items():
    for dt in ['10', '5']:
        d = json.loads(raw)
        d['static']['step_s'] = float(dt)
        d['static']['windows'] = [[idx, a, b, 0.1]]
        old = d['static']['identity']
        d['static']['identity'] = hashlib.sha256((old + f':window={idx},{a},{b},0.1:step_s={dt}').encode()).hexdigest()
        data = json.dumps(d, separators=(',', ':')).encode()
        out = f'{OUT}/valley_weekday_s7.bottleneck_{name}.dt{dt}.json'
        open(out, 'wb').write(data)
        rows.append({'variant': name, 'dt': float(dt), 'link': LINK, 'cell_index': idx, 'window': [idx, a, b, 0.1],
                     'source_sha256': hashlib.sha256(raw).hexdigest(), 'output': out,
                     'output_sha256': hashlib.sha256(data).hexdigest(), 'group_row': m['static']['groups'][idx]})
json.dump(rows, open(f'{OUT}/BOTTLENECK_DERIVATION.json', 'w'), indent=1)
print(json.dumps({'cell_index': idx, 'group_row': m['static']['groups'][idx], 'files': len(rows)}))
