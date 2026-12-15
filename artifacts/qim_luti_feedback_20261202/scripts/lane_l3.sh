#!/usr/bin/env bash
# L3: node-first vs weighted source admission (admit=offer, multimodal arterial-high). Usage: lane_l3.sh
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
MMR=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
B=$R/bin/metroflow-qim-run.l3
O=$R/l3
I=$R/inputs
L4=$R/l4
mkdir -p $O
M5=$OLDM/valley_weekday_s7.dt5.json
TH=$OLDM/valley_weekday_s7.bottleneck_thru10.dt5.json
CL=$MMR/manifests/valley_weekday_s7.bridge_closure.dt5.json
run() { QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0" $R/run_qim.sh $O $1 $2 "$3" 43200,86400; }
for src in event weighted; do
  run base_$src $M5 "kinematic-wave;admit=offer;source=$src;mm=$I/valley.dt5.arterial-high.mm.json"
  run thru10_$src $TH "kinematic-wave;admit=offer;source=$src;mm=$I/thru10.arterial-high.mm.json"
  run CLfix_$src $CL "kinematic-wave;admit=offer;source=$src;mm=$L4/closure.arterial-high.mm.json"
  run CLdyn_$src $CL "kinematic-wave;admit=offer;source=$src;routing=dynamic;mm=$L4/closure.arterial-high.mm.json"
done
echo done > $O/done
