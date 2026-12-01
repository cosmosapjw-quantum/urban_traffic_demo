#!/usr/bin/env bash
# Experiment D2 (second crossing g9:20 -> g9:22) and switching-threshold sensitivity.
#   A2fixed / A2dyn   original demand, network + second crossing, fixed / dynamic routes
#   D2fixed / D2      thru10 bottleneck + second crossing, fixed / dynamic routes
#   C_a30, D_a30, D2_a30  dynamic with abs_gain 30 s and rel_gain 0.10 (dt 5 s only)
set -u
RAW=/home/cosmosapjw/metroflow_qim_routing_raw_20261202
B=${QIM_BIN:-$RAW/bin/metroflow-qim-run.r4}
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
O=$RAW/exp4
FIX="kinematic-wave"
DYN="kinematic-wave;routing=dynamic"
A30="kinematic-wave;routing=dynamic;route_abs=30;route_rel=0.1"
CELLS=44,50,52,54,1586,46,48,0,42,1582
DIG=21600,30000,36000,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10 METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=$CELLS METROFLOW_QIM_OD_TIMES=28800,43200,64800 METROFLOW_QIM_OD_OUT=$O/$1.od.csv METROFLOW_QIM_CELL_FLAGS=1" \
    $RAW/run_qim.sh $O $1 $2 "$3" $DIG
}
lane() {
  dt=$1
  run A2fixed_dt$dt $RAW/manifests/valley_weekday_s7.crossing2.dt$dt.json "$FIX"
  run A2dyn_dt$dt $RAW/manifests/valley_weekday_s7.crossing2.dt$dt.json "$DYN"
  run D2fixed_dt$dt $RAW/manifests/valley_weekday_s7.bottleneck_thru10_crossing2.dt$dt.json "$FIX"
  run D2_dt$dt $RAW/manifests/valley_weekday_s7.bottleneck_thru10_crossing2.dt$dt.json "$DYN"
  echo done > $O/lane2_dt$dt.done
}
sens() {
  run Ca30_dt5 $OLDM/valley_weekday_s7.bottleneck_thru10.dt5.json "$A30"
  run Da30_dt5 $RAW/manifests/valley_weekday_s7.bottleneck_thru10_bypass.dt5.json "$A30"
  run D2a30_dt5 $RAW/manifests/valley_weekday_s7.bottleneck_thru10_crossing2.dt5.json "$A30"
  run Aa30_dt5 $OLDM/valley_weekday_s7.dt5.json "$A30"
  echo done > $O/lane2_sens.done
}
lane 5 > $O/lane2_dt5.log 2>&1 &
lane 10 > $O/lane2_dt10.log 2>&1 &
sens > $O/lane2_sens.log 2>&1 &
wait
echo done > $O/all2.done
