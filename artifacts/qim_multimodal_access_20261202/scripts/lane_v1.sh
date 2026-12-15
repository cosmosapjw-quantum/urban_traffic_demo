#!/usr/bin/env bash
# Valley (dt 5 s, QIM-KW, same demand): car-only reference and the multimodal service candidates on
# the base network; the bridge-sidewalk counterfactual. Accessibility snapshots 07:00 08:00 12:00 17:30.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
B=${QIM_BIN:-$R/bin/metroflow-qim-run.m2}
O=$R/v1
I=$R/inputs_exp
mkdir -p $O
sha256sum $B > $O/binary.sha256
AT=25200,28800,43200,63000
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=$AT METROFLOW_QIM_ACCESS_OUT=$O/$1.access.json METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
BASE=$OLDM/valley_weekday_s7.dt5.json
run A_ref $BASE "kinematic-wave"
for S in none original24 k12paired48 arterial-base arterial-high; do
  run mm_$S $BASE "kinematic-wave;mm=$I/base.$S.mm.json"
done
run mm_arterial-base_bridge $BASE "kinematic-wave;mm=$I/base.arterial-base.bridge_urban.mm.json"
run mm_arterial-high_bridge $BASE "kinematic-wave;mm=$I/base.arterial-high.bridge_urban.mm.json"
echo done > $O/lane_v1.done
