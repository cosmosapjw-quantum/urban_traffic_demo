#!/usr/bin/env bash
# G1 repeats (kinematic wave, dt 10) after the T04 lanes, and G4b at dt 2.5.
set -u
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
while [ ! -f $RAW/t04/all.done ]; do sleep 5; done
for c in valley river coastal; do
  ( for r in 2 3; do $RAW/batch_city.sh $RAW/g1 $c 10 "kinematic-wave|kw_r$r"; done ) &
done
wait
for spec in "spatial-queue|sq" "kinematic-wave|kw"; do
  s=${spec%%|*}; l=${spec##*|}
  QIM_BIN=$RAW/bin/metroflow-qim-run.f3b QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10" $RAW/run_qim.sh $RAW/g4b valley_thru10_dt2.5_$l $RAW/manifests/valley_weekday_s7.bottleneck_thru10.dt2.5.json "$s" "21600,30000,36000,43200,86400"
done
echo done > $RAW/g1/all.done
