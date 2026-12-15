#!/usr/bin/env bash
# R1 city lanes with the qim-road-v4 / qim-engine-v2 binary: v3-legacy regression against the
# previous round (holes=step;source=step;merge=index), v4 KW refinement 10/5/2.5 s on the three
# cities, SQ reference at 10 s, through-link bottleneck thru10/thru20 at 10/5/2.5/1.25 s, restart.
set -u
RAW=/home/cosmosapjw/metroflow_qim_routing_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_routing_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
BASEM=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests
O=$RAW/r1
mkdir -p $O
sha256sum $RAW/bin/metroflow-qim-run.r1 > $O/binary.sha256
man() { # city dt
  case $1 in valley) M=valley_weekday_s7;; river) M=river_weekday_s17;; coastal) M=coastal_weekend_s41;; esac
  if [ "$2" = "10" ]; then echo $BASEM/$M.dt10.json; else echo $OLDM/$M.dt$2.json; fi
}
DIG=25200,30000,43200,86400
city_lane() {
  c=$1
  $RAW/run_qim.sh $O ${c}_dt10_kwlegacy $(man $c 10) "kinematic-wave;holes=step;source=step;merge=index" $DIG
  for dt in 10 5 2.5; do $RAW/run_qim.sh $O ${c}_dt${dt}_kw $(man $c $dt) "kinematic-wave" $DIG; done
  $RAW/run_qim.sh $O ${c}_dt10_sq $(man $c 10) "spatial-queue" $DIG
  echo done > $O/lane_$c.done
}
bottleneck_lane() {
  for v in thru10 thru20; do
    for dt in 10 5 2.5 1.25; do
      if [ "$dt" = "1.25" ]; then M=$RAW/manifests/valley_weekday_s7.bottleneck_$v.dt1.25.json; else M=$OLDM/valley_weekday_s7.bottleneck_$v.dt$dt.json; fi
      QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10" $RAW/run_qim.sh $O valley_${v}_dt${dt}_kw $M "kinematic-wave" "21600,30000,36000,43200,86400"
    done
  done
  QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10" $RAW/run_qim.sh $O valley_thru10_dt10_kwlegacy $OLDM/valley_weekday_s7.bottleneck_thru10.dt10.json "kinematic-wave;holes=step;source=step;merge=index" "21600,30000,36000,43200,86400"
  echo done > $O/lane_bottleneck.done
}
restart_lane() {
  B=$RAW/bin/metroflow-qim-run.r1
  M=$(man valley 10)
  cd $WT
  env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/restart_valley_save.time prlimit --as=8589934592 -- \
    $B --save $M 30000 "kinematic-wave" $O/restart_valley_state.bin $O/restart_valley_save.json > $O/restart_valley_save.stdout 2>&1
  echo $? > $O/restart_valley_save.exit
  env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/restart_valley_resume.time prlimit --as=8589934592 -- \
    $B --resume $M $O/restart_valley_state.bin 86400 "kinematic-wave" $O/restart_valley_resume.json > $O/restart_valley_resume.stdout 2>&1
  echo $? > $O/restart_valley_resume.exit
  echo done > $O/lane_restart.done
}
city_lane valley > $O/lane_valley.log 2>&1 &
city_lane river > $O/lane_river.log 2>&1 &
city_lane coastal > $O/lane_coastal.log 2>&1 &
bottleneck_lane > $O/lane_bottleneck.log 2>&1 &
restart_lane > $O/lane_restart.log 2>&1 &
wait
echo done > $O/all.done
