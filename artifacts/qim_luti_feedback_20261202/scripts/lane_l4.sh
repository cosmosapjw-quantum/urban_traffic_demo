#!/usr/bin/env bash
# L4: bus detours around the announced bridge closure (Valley, 07:00-12:00). Usage: lane_l4.sh
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
MMR=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
B=$R/bin/metroflow-qim-run.l4
P=$R/bin/metroflow-qim-mm-prepare.l4
MAT=$WT/scenarios/v1/release_matrix.json
CL=$MMR/manifests/valley_weekday_s7.bridge_closure.dt5.json
O=$R/l4
mkdir -p $O
cd $WT
for s in arterial-high original24; do
  $P $WT $MAT valley_weekday_s7 $CL $s $O/closure.$s.mm.json > $O/closure.$s.mm.json.summary.json 2> $O/closure.$s.err
  $P $WT $MAT valley_weekday_s7 $CL $s $O/closure.$s.detour.mm.json bus_detour > $O/closure.$s.detour.mm.json.summary.json 2> $O/closure.$s.detour.err
done
run() { QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_MM_TRIPS=$O/$1.mmtrips.csv" $R/run_qim.sh $O $1 $CL "$2" 43200,86400; }
for s in arterial-high original24; do
  for r in fixed dynamic; do
    rs=""; [ $r = dynamic ] && rs=";routing=dynamic"
    run CL_${s}_${r}_nodetour "kinematic-wave;admit=offer$rs;mm=$O/closure.$s.mm.json"
    run CL_${s}_${r}_detour "kinematic-wave;admit=offer$rs;mm=$O/closure.$s.detour.mm.json"
  done
done
echo done > $O/done
