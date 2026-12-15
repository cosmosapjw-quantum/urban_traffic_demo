#!/usr/bin/env python3
"""Independent test-only factor/byte oracle; not a production backend."""
import hashlib
import json
import sys
from pathlib import Path

r, inputs = map(Path, sys.argv[1:3])
cases = ['river_weekday_s17', 'coastal_weekend_s41', 'valley_weekday_s7']
bindings = []
def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()
for case in cases:
    p = r / case
    def read(k):
        return json.loads((p / k / 'manifest.json').read_text())['calendar']
    j, m, t, d = [read(k) for k in ['joint', 'new-mode', 'new-time', 'new-destination']]
    assert j['modes'] == m['modes']
    assert j['targets'] == t['targets'] and j['profiles'] == t['profiles']
    assert j['destination_choice'] == d['destination_choice']
    source = {k + '_sha256': sha(inputs / case / (k + '.json'))
              for k in ['manifest', 'mm', 'day', 'access']}
    for kind in ['new-mode', 'new-time', 'new-destination', 'joint']:
        update = json.loads((p / kind / 'update.json').read_text())
        assert update['prior_manifest_sha256'] == source['manifest_sha256']
        assert update['prior_day_sha256'] == source['day_sha256']
        assert update['policy']['prior_access_sha256'] == source['access_sha256']
    for kind in ['mode', 'time', 'destination']:
        for name in ['manifest.json', 'mm.json', 'update.json']:
            assert (p / ('old-' + kind) / name).read_bytes() == (p / ('new-' + kind) / name).read_bytes()
    for name in ['manifest.json', 'mm.json', 'update.json']:
        assert (p / 'joint' / name).read_bytes() == (p / 'joint4avx' / name).read_bytes()
    bindings.append({'case': case, 'source': source,
                     'joint_manifest_sha256': sha(p / 'joint' / 'manifest.json'),
                     'single_manifest_sha256': {k: sha(p / ('new-' + k) / 'manifest.json')
                                               for k in ['mode', 'time', 'destination']}})
print(json.dumps({'independent_oracle': 'factor-wise output content comparison',
                  'cases': cases, 'all_factors_match_single_update': True,
                  'legacy_byte_comparisons': 27, 'worker_byte_comparisons': 9,
                  'bindings': bindings, 'source_script_sha256': sha(__file__)}, sort_keys=True))
