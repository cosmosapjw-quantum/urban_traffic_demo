#!/usr/bin/env bash
# Binary m4 (movement diagnostics, unconditional realized reach): Valley multimodal runs of lanes v1
# and v2 again for the realized-reach measure; their state digests must equal the earlier runs'.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
RTM=/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests
B=${QIM_BIN:-$R/bin/metroflow-qim-run.m4}
O=$R/v5
I=$R/inputs_exp
mkdir -p $O
sha256sum $B > $O/binary.sha256
AT=25200,28800,43200,63000
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=$AT METROFLOW_QIM_ACCESS_OUT=$O/$1.access.json METROFLOW_QIM_MM_TRIPS=$O/$1.mmtrips.csv METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1,44" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
BASE=$OLDM/valley_weekday_s7.dt5.json
for S in none original24 k12paired48 arterial-base arterial-high; do run mm_$S $BASE "kinematic-wave;mm=$I/base.$S.mm.json"; done
run mm_arterial-base_bridge $BASE "kinematic-wave;mm=$I/base.arterial-base.bridge_urban.mm.json"
run mm_arterial-high_bridge $BASE "kinematic-wave;mm=$I/base.arterial-high.bridge_urban.mm.json"
TH=$OLDM/valley_weekday_s7.bottleneck_thru10.dt5.json
D2=$RTM/valley_weekday_s7.bottleneck_thru10_crossing2.dt5.json
CL=$R/manifests/valley_weekday_s7.bridge_closure.dt5.json
run B_mm $TH "kinematic-wave;mm=$I/thru10.arterial-high.mm.json"
run C_mm $TH "kinematic-wave;routing=dynamic;mm=$I/thru10.arterial-high.mm.json"
run D2_mm $D2 "kinematic-wave;routing=dynamic;mm=$I/crossing2.arterial-high.mm.json"
run CLfix_mm $CL "kinematic-wave;mm=$I/closure.arterial-high.mm.json"
run CLdyn_mm $CL "kinematic-wave;routing=dynamic;mm=$I/closure.arterial-high.mm.json"
echo done > $O/lane_v5.done
