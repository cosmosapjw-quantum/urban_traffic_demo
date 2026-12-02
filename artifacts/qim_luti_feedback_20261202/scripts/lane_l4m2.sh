#!/usr/bin/env bash
# L4 after the review repairs (m2): detours with the junction turn rule, bus-km and passenger-km as
# driven. Same closure, services and laws as lane_l4.sh. Usage: lane_l4m2.sh
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
MMR=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
B=$R/bin/metroflow-qim-run.m2
P=$R/bin/metroflow-qim-mm-prepare.m2
MAT=$WT/scenarios/v1/release_matrix.json
CL=$MMR/manifests/valley_weekday_s7.bridge_closure.dt5.json
O=$R/l4m2
mkdir -p $O
cd $WT
sha256sum $B $P > $O/binary.sha256
for s in arterial-high original24; do
  $P $WT $MAT valley_weekday_s7 $CL $s $O/closure.$s.mm.json > $O/closure.$s.mm.json.summary.json 2> $O/closure.$s.err
  $P $WT $MAT valley_weekday_s7 $CL $s $O/closure.$s.detour.mm.json bus_detour > $O/closure.$s.detour.mm.json.summary.json 2> $O/closure.$s.detour.err
done
run() { QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_MM_TRIPS=$O/$1.mmtrips.csv" $R/run_qim.sh $O $1 $CL "$2" 43200,86400; }
for s in arterial-high original24; do
  for r in fixed dynamic; do
    rs=""; [ $r = dynamic ] && rs=";routing=dynamic"
    run CL_${s}_${r}_nodetour "kinematic-wave;admit=offer$rs;mm=$O/closure.$s.mm.json" &
    run CL_${s}_${r}_detour "kinematic-wave;admit=offer$rs;mm=$O/closure.$s.detour.mm.json" &
    wait
  done
done
echo done > $O/done
