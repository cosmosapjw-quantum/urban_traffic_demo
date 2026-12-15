#!/usr/bin/env bash
# Movement-level delay observation (A) on the single-FIFO bridge and the turn-pocket geometry (B)
# for the bridge-head bypass, car-only, dt 5 s, same demand. Cells: 0 bridge (upstream part with the
# pocket), 1587 main lane group, 1588 pocket, 1586 bypass, 44 bottleneck.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
RTM=/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
B=${QIM_BIN:-$R/bin/metroflow-qim-run.m4}
O=$R/v4
M=$R/manifests
mkdir -p $O
sha256sum $B > $O/binary.sha256
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_MOVEMENT_CELLS=0,1587,1588,44,1586 METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0,44,1586,1587,1588 METROFLOW_QIM_WATCH_UPSTREAM=44:6" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
FIX="kinematic-wave"
DYN="kinematic-wave;routing=dynamic"
run D_fifo_dyn $RTM/valley_weekday_s7.bottleneck_thru10_bypass.dt5.json "$DYN"
run D_fifo_fix $RTM/valley_weekday_s7.bottleneck_thru10_bypass.dt5.json "$FIX"
run D_pocket_dyn $M/valley_weekday_s7.bottleneck_thru10_bypass_pocket.dt5.json "$DYN"
run D_pocket_fix $M/valley_weekday_s7.bottleneck_thru10_bypass_pocket.dt5.json "$FIX"
run A_pocket_fix $M/valley_weekday_s7.bypass_pocket.dt5.json "$FIX"
run A_bypass_fix $RTM/valley_weekday_s7.bypass.dt5.json "$FIX"
echo done > $O/lane_v4.done
