#!/usr/bin/env bash
# Final-binary regression (m6 = committed head 8683e63e): car-only reference, multimodal
# arterial-high and the dynamic-route closure; digests must equal lanes v1/v2/v5.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
B=$R/bin/metroflow-qim-run.m6
O=$R/v8
I=$R/inputs_exp
mkdir -p $O
sha256sum $B > $O/binary.sha256
DIG=28800,43200,86400
run() { QIM_BIN=$B $R/run_qim.sh $O $1 $2 "$3" $DIG; }
run A_ref $OLDM/valley_weekday_s7.dt5.json "kinematic-wave"
run mm_arterial-high $OLDM/valley_weekday_s7.dt5.json "kinematic-wave;mm=$I/base.arterial-high.mm.json"
run CLdyn_mm $R/manifests/valley_weekday_s7.bridge_closure.dt5.json "kinematic-wave;routing=dynamic;mm=$I/closure.arterial-high.mm.json"
python3 - <<'EOF'
import json
R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
d = lambda f: {x["time_s"]: x["sha256"] for x in json.load(open(f))["state_digests"]}
for a, b in [("v8/A_ref", "v1/A_ref"), ("v8/mm_arterial-high", "v5/mm_arterial-high"), ("v8/CLdyn_mm", "v5/CLdyn_mm")]:
    print(a, "equals", b, d(f"{R}/{a}.json") == d(f"{R}/{b}.json"))
EOF
echo done > $O/lane_v8.done
