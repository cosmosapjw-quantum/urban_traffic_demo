#!/usr/bin/env bash
# Bottleneck and bypass experiments with one law (QIM-KW, w = 5 m/s) and one demand (Valley weekday s7):
#   A   original network, fixed routes          A-dyn  original network, dynamic route choice
#   B   through-link bottleneck, fixed routes    C      same bottleneck, dynamic route choice
#   C0  same, departure choice only (enroute=off)
#   D   bottleneck + bypass, dynamic route choice  D-fixed  bottleneck + bypass, fixed routes
# at dt = 5 s (provisional default) and 10 s; dynamic baselines of River and Coastal at 5 s.
set -u
RAW=/home/cosmosapjw/metroflow_qim_routing_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_routing_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
BASEM=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests
B=${QIM_BIN:-$RAW/bin/metroflow-qim-run.r4}
O=$RAW/exp4
mkdir -p $O
sha256sum $B > $O/binary.sha256
FIX="kinematic-wave"
DYN="kinematic-wave;routing=dynamic"
DEP="kinematic-wave;routing=dynamic;enroute=off"
CELLS=44,50,52,54,1586,46,48,0
DIG=21600,30000,36000,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10 METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=$CELLS METROFLOW_QIM_OD_TIMES=28800,43200,64800 METROFLOW_QIM_OD_OUT=$O/$1.od.csv METROFLOW_QIM_CELL_FLAGS=1" \
    $RAW/run_qim.sh $O $1 $2 "$3" $DIG
}
lane() { # dt
  dt=$1
  if [ "$dt" = "10" ]; then A=$BASEM/valley_weekday_s7.dt10.json; else A=$OLDM/valley_weekday_s7.dt$dt.json; fi
  BN=$OLDM/valley_weekday_s7.bottleneck_thru10.dt$dt.json
  BY=$RAW/manifests/valley_weekday_s7.bottleneck_thru10_bypass.dt$dt.json
  run A_dt$dt $A "$FIX"
  run Adyn_dt$dt $A "$DYN"
  run B_dt$dt $BN "$FIX"
  run C_dt$dt $BN "$DYN"
  run C0_dt$dt $BN "$DEP"
  run D_dt$dt $BY "$DYN"
  run Dfixed_dt$dt $BY "$FIX"
  echo done > $O/lane_dt$dt.done
}
cities() {
  QIM_BIN=$B $RAW/run_qim.sh $O river_dyn_dt5 $OLDM/river_weekday_s17.dt5.json "$DYN" 25200,30000,43200,86400
  QIM_BIN=$B $RAW/run_qim.sh $O river_fix_dt5 $OLDM/river_weekday_s17.dt5.json "$FIX" 25200,30000,43200,86400
  QIM_BIN=$B $RAW/run_qim.sh $O coastal_dyn_dt5 $OLDM/coastal_weekend_s41.dt5.json "$DYN" 25200,30000,43200,86400
  QIM_BIN=$B $RAW/run_qim.sh $O coastal_fix_dt5 $OLDM/coastal_weekend_s41.dt5.json "$FIX" 25200,30000,43200,86400
  echo done > $O/lane_cities.done
}
lane 5 > $O/lane_dt5.log 2>&1 &
lane 10 > $O/lane_dt10.log 2>&1 &
cities > $O/lane_cities.log 2>&1 &
wait
echo done > $O/all.done
