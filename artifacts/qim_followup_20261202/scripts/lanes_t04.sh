#!/usr/bin/env bash
# T04 / G6 / G4 experiment lanes with the F3 binary (one thread per run, AS 8 GiB).
set -u
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
O=$RAW/t04
mkdir -p $O
sha256sum $RAW/bin/metroflow-qim-run > $O/binary.sha256
city_lane() {
  c=$1
  $RAW/batch_city.sh $O $c 10 "spatial-queue|sq" "kinematic-wave|kw" "point-queue|pq"
  $RAW/batch_city.sh $O $c 5 "spatial-queue|sq" "kinematic-wave|kw" "point-queue|pq"
  $RAW/batch_city.sh $O $c 2.5 "spatial-queue|sq" "kinematic-wave|kw" "point-queue|pq"
  $RAW/batch_city.sh $O $c 10 "spatial-queue;replica=2|sqm2" "spatial-queue;replica=4|sqm4" "kinematic-wave;replica=2|kwm2" "kinematic-wave;replica=4|kwm4"
  echo done > $O/lane_$c.done
}
bottleneck_lane() {
  for v in peak allday; do
    for spec in "spatial-queue|sq" "kinematic-wave|kw" "point-queue|pq"; do
      s=${spec%%|*}; l=${spec##*|}
      QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=776:8" $RAW/run_qim.sh $O valley_bn${v}_dt10_$l $RAW/manifests/valley_weekday_s7.bottleneck_$v.dt10.json "$s" "21600,36000,43200,86400"
    done
  done
  for spec in "spatial-queue|sq" "kinematic-wave|kw"; do
    s=${spec%%|*}; l=${spec##*|}
    QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=776:8" $RAW/run_qim.sh $O valley_bnpeak_dt5_$l $RAW/manifests/valley_weekday_s7.bottleneck_peak.dt5.json "$s" "21600,36000,43200,86400"
  done
  echo done > $O/lane_bottleneck.done
}
city_lane valley > $O/lane_valley.log 2>&1 &
city_lane river > $O/lane_river.log 2>&1 &
city_lane coastal > $O/lane_coastal.log 2>&1 &
bottleneck_lane > $O/lane_bottleneck.log 2>&1 &
wait
echo done > $O/all.done
