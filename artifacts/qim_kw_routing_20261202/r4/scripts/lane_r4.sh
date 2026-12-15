#!/usr/bin/env bash
# R4 checks after the route-choice review repairs: unit tests; fixed routing with exports equals R1;
# dynamic routing on the announced bridge closure (real switches): exports do not change digests,
# two runs identical, fresh-process restart inside the closure; no future information (future50).
set -u
RAW=/home/cosmosapjw/metroflow_qim_routing_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_routing_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
BASEM=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests
B=${QIM_BIN:-$RAW/bin/metroflow-qim-run.r4}
O=$RAW/r4
mkdir -p $O
sha256sum $B > $O/binary.sha256
DYN="kinematic-wave;routing=dynamic"
CL=$RAW/manifests/valley_weekday_s7.bridge_closure.dt10.json
unit() {
  cd $WT
  nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 --nocapture > $O/unit.log 2>&1
  echo $? > $O/unit.exit
}
lane_a() {
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/valley_fixed_observe.trips.csv METROFLOW_QIM_TRIP_CELLS=44,50 METROFLOW_QIM_OD_TIMES=28800 METROFLOW_QIM_OD_OUT=$O/valley_fixed_observe.od.csv" \
    $RAW/run_qim.sh $O valley_fixed_observe $BASEM/valley_weekday_s7.dt10.json "kinematic-wave" 25200,30000,43200,86400
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/closure_dyn.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1 METROFLOW_QIM_OD_TIMES=28800,43200 METROFLOW_QIM_OD_OUT=$O/closure_dyn.od.csv METROFLOW_QIM_WATCH_UPSTREAM=0:6" \
    $RAW/run_qim.sh $O closure_dyn $CL "$DYN" 25200,30000,43200,86400
  QIM_BIN=$B $RAW/run_qim.sh $O closure_dyn_noexport $CL "$DYN" 25200,30000,43200,86400
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/closure_fix.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1 METROFLOW_QIM_WATCH_UPSTREAM=0:6" \
    $RAW/run_qim.sh $O closure_fix $CL "kinematic-wave" 25200,30000,43200,86400
  echo done > $O/lane_a.done
}
lane_b() {
  cd $WT
  env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $B --save $CL 30000 "$DYN" $O/restart_closure_state.bin $O/restart_closure_save.json > $O/restart_closure_save.stdout 2>&1
  echo $? > $O/restart_closure_save.exit
  env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $B --resume $CL $O/restart_closure_state.bin 86400 "$DYN" $O/restart_closure_resume.json > $O/restart_closure_resume.stdout 2>&1
  echo $? > $O/restart_closure_resume.exit
  QIM_BIN=$B $RAW/run_qim.sh $O future50_dyn $RAW/manifests/valley_weekday_s7.bottleneck_thru10_future50.dt10.json "$DYN" 21600,30000,36000,43200,49990,86400
  QIM_BIN=$B $RAW/run_qim.sh $O thru10_dyn_ref $OLDM/valley_weekday_s7.bottleneck_thru10.dt10.json "$DYN" 21600,30000,36000,43200,49990,86400
  echo done > $O/lane_b.done
}
unit > $O/lane_unit.log 2>&1 &
lane_a > $O/lane_a.log 2>&1 &
lane_b > $O/lane_b.log 2>&1 &
wait
echo done > $O/all.done
