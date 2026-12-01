#!/usr/bin/env bash
set -u
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
O=$RAW/g4b
for v in thru10 thru50; do
  for spec in "spatial-queue|sq" "kinematic-wave|kw" "point-queue|pq"; do
    s=${spec%%|*}; l=${spec##*|}
    QIM_BIN=$RAW/bin/metroflow-qim-run.f3b QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10" $RAW/run_qim.sh $O valley_${v}_dt10_$l $RAW/manifests/valley_weekday_s7.bottleneck_$v.dt10.json "$s" "21600,30000,36000,43200,86400"
  done
done
for spec in "spatial-queue|sq" "kinematic-wave|kw"; do
  s=${spec%%|*}; l=${spec##*|}
  QIM_BIN=$RAW/bin/metroflow-qim-run.f3b QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10" $RAW/run_qim.sh $O valley_thru10_dt5_$l $RAW/manifests/valley_weekday_s7.bottleneck_thru10.dt5.json "$s" "21600,30000,36000,43200,86400"
done
echo done > $O/lane.done
