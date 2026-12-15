#!/usr/bin/env bash
# R2 checks of dynamic routing: unit tests; fixed routing with observation-only exports equals R1;
# dynamic routing determinism (two runs) and fresh-process restart; first bottleneck runs B/C.
set -u
RAW=/home/cosmosapjw/metroflow_qim_routing_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_routing_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
BASEM=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests
B=${QIM_BIN:-$RAW/bin/metroflow-qim-run.r2a}
O=$RAW/r2
mkdir -p $O
sha256sum $B > $O/binary.sha256
V=$BASEM/valley_weekday_s7.dt10.json
DYN="kinematic-wave;routing=dynamic"
DIG=25200,30000,43200,86400
unit() {
  cd $WT
  nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 --nocapture > $O/unit.log 2>&1
  echo $? > $O/unit.exit
}
runs_a() {
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/valley_fixed_observe.trips.csv METROFLOW_QIM_TRIP_CELLS=44,50,52,54 METROFLOW_QIM_OD_TIMES=28800,43200 METROFLOW_QIM_OD_OUT=$O/valley_fixed_observe.od.csv" \
    $RAW/run_qim.sh $O valley_fixed_observe $V "kinematic-wave" $DIG
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/valley_dyn_a.trips.csv METROFLOW_QIM_TRIP_CELLS=44,50,52,54" $RAW/run_qim.sh $O valley_dyn_a $V "$DYN" $DIG
  QIM_BIN=$B $RAW/run_qim.sh $O valley_dyn_b $V "$DYN" $DIG
  echo done > $O/lane_a.done
}
runs_b() {
  cd $WT
  env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $B --save $V 30000 "$DYN" $O/restart_dyn_state.bin $O/restart_dyn_save.json > $O/restart_dyn_save.stdout 2>&1
  echo $? > $O/restart_dyn_save.exit
  env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $B --resume $V $O/restart_dyn_state.bin 86400 "$DYN" $O/restart_dyn_resume.json > $O/restart_dyn_resume.stdout 2>&1
  echo $? > $O/restart_dyn_resume.exit
  echo done > $O/lane_b.done
}
runs_c() {
  M=$OLDM/valley_weekday_s7.bottleneck_thru10.dt10.json
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10 METROFLOW_QIM_TRIP_TABLE=$O/thru10_fixed.trips.csv METROFLOW_QIM_TRIP_CELLS=44,50,52,54" \
    $RAW/run_qim.sh $O thru10_fixed $M "kinematic-wave" "21600,30000,36000,43200,86400"
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10 METROFLOW_QIM_TRIP_TABLE=$O/thru10_dyn.trips.csv METROFLOW_QIM_TRIP_CELLS=44,50,52,54" \
    $RAW/run_qim.sh $O thru10_dyn $M "$DYN" "21600,30000,36000,43200,86400"
  echo done > $O/lane_c.done
}
unit > $O/lane_unit.log 2>&1 &
runs_a > $O/lane_a.log 2>&1 &
runs_b > $O/lane_b.log 2>&1 &
runs_c > $O/lane_c.log 2>&1 &
wait
echo done > $O/all.done
