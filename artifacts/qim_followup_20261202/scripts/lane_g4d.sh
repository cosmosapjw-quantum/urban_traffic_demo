#!/usr/bin/env bash
# G4d: moderate through-link bottlenecks (20 % and 30 % of capacity on cell 44, 06:00-10:00),
# where the jam density k_j and the LWR congested density k_b = k_j - q_b/w differ more than at
# 10 %, so that the spatial queue and the kinematic wave should separate. Manifests derived from
# the unchanged dt = 10 s Valley manifest; only static.windows, static.step_s and the identity change.
set -u
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
O=$RAW/g4c
python3 -I - <<'EOF'
import hashlib, json
WT = '/home/cosmosapjw/metroflow_qim_followup_20261202'
RAW = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202'
src = WT + '/artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json'
raw = open(src, 'rb').read()
rows = json.load(open(RAW + '/manifests/BOTTLENECK_THROUGH_DERIVATION.json'))
for frac in (0.2, 0.3):
    for dt in ('10', '5'):
        d = json.loads(raw)
        d['static']['step_s'] = float(dt)
        d['static']['windows'] = [[44, 21600.0, 36000.0, frac]]
        old = d['static']['identity']
        d['static']['identity'] = hashlib.sha256((old + f':window=44,21600.0,36000.0,{frac}:step_s={dt}').encode()).hexdigest()
        data = json.dumps(d, separators=(',', ':')).encode()
        name = f'thru{int(round(frac * 100))}'
        out = f'{RAW}/manifests/valley_weekday_s7.bottleneck_{name}.dt{dt}.json'
        open(out, 'wb').write(data)
        rows.append({'variant': name, 'dt': float(dt), 'link': 's:g10:22>g10:23|0', 'cell_index': 44, 'window': [44, 21600.0, 36000.0, frac],
                     'source_sha256': hashlib.sha256(raw).hexdigest(), 'output': out.replace(RAW + '/', ''),
                     'output_sha256': hashlib.sha256(data).hexdigest()})
json.dump(rows, open(RAW + '/manifests/BOTTLENECK_THROUGH_DERIVATION.json', 'w'), indent=1)
print('manifests', len(rows))
EOF
run() {
  QIM_BIN=$RAW/bin/metroflow-qim-run.f4 QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10" \
    $RAW/run_qim.sh $O valley_$1_dt$2_$3 $RAW/manifests/valley_weekday_s7.bottleneck_$1.dt$2.json "$4" "21600,30000,36000,43200,86400"
}
( run thru20 10 sq spatial-queue; run thru20 10 kw kinematic-wave; run thru20 10 pq point-queue ) &
( run thru30 10 sq spatial-queue; run thru30 10 kw kinematic-wave ) &
( run thru20 5 sq spatial-queue; run thru20 5 kw kinematic-wave ) &
wait
( run thru30 5 sq spatial-queue; run thru30 5 kw kinematic-wave ) 
echo done > $O/lane_d.done
