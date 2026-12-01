#!/usr/bin/env bash
# Route-choice checks with capacity windows (dt 10 s): no future information (future50 vs thru10),
# announced bridge closure 07:00-12:00 with fixed and dynamic routes.
set -u
RAW=/home/cosmosapjw/metroflow_qim_routing_raw_20261202
B=${QIM_BIN:-$RAW/bin/metroflow-qim-run.r2}
O=$RAW/exp_windows
mkdir -p $O
sha256sum $B > $O/binary.sha256
DYN="kinematic-wave;routing=dynamic"
QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/future50_dyn.trips.csv METROFLOW_QIM_TRIP_CELLS=44,50" \
  $RAW/run_qim.sh $O future50_dyn $RAW/manifests/valley_weekday_s7.bottleneck_thru10_future50.dt10.json "$DYN" 21600,30000,36000,43200,49990,86400
QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/thru10_dyn_ref.trips.csv METROFLOW_QIM_TRIP_CELLS=44,50" \
  $RAW/run_qim.sh $O thru10_dyn_ref /home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests/valley_weekday_s7.bottleneck_thru10.dt10.json "$DYN" 21600,30000,36000,43200,49990,86400
for spec in "kinematic-wave|fix" "$DYN|dyn"; do
  s=${spec%%|*}; l=${spec##*|}
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=0:6 METROFLOW_QIM_TRIP_TABLE=$O/closure_$l.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1" \
    $RAW/run_qim.sh $O closure_$l $RAW/manifests/valley_weekday_s7.bridge_closure.dt10.json "$s" 25200,30000,43200,86400
done
echo done > $O/all.done
