#!/usr/bin/env bash
# G4e: Delta t = 2.5 s for the moderate through-link bottlenecks (20 % and 30 %), to check the
# time-grid convergence of the delay, which changed by about 13 % from 10 to 5 s at 20 %.
set -u
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
O=$RAW/g4c
python3 -I - <<'EOF'
import hashlib, json
WT = '/home/cosmosapjw/metroflow_qim_followup_20261202'
RAW = '/home/cosmosapjw/metroflow_qim_followup_raw_20261202'
src = WT + '/artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json'
raw = open(src, 'rb').read()
rows = json.load(open(RAW + '/manifests/BOTTLENECK_THROUGH_DERIVATION.json'))
for frac in (0.2, 0.3):
    dt = '2.5'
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
run thru20 2.5 sq spatial-queue &
run thru20 2.5 kw kinematic-wave &
run thru30 2.5 sq spatial-queue &
run thru30 2.5 kw kinematic-wave &
wait
echo done > $O/lane_e.done
