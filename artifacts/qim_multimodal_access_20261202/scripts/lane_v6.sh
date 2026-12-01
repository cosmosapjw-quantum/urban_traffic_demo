#!/usr/bin/env bash
# Next land-use epoch (growth step applied from the epoch-0 realized accessibility) with the
# multimodal layer: input prepared with lineage (m5 prepare), runtime m4.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
B=${QIM_BIN:-$R/bin/metroflow-qim-run.m4}
O=$R/v6
I=$R/inputs_exp
mkdir -p $O
sha256sum $B > $O/binary.sha256
AT=25200,28800,43200,63000
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=$AT METROFLOW_QIM_ACCESS_OUT=$O/$1.access.json METROFLOW_QIM_MM_TRIPS=$O/$1.mmtrips.csv METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1,44" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
run epoch1_mm_arterial-high $R/luti_valley_high/next_manifest.dt5.json "kinematic-wave;mm=$I/epoch1.arterial-high.mm.json"
echo done > $O/lane_v6.done
