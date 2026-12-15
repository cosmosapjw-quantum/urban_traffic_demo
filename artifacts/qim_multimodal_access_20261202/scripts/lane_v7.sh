#!/usr/bin/env bash
# Targeted frequency candidate: arterial-base everywhere, headways halved only on the chain with the
# highest load factor of the arterial-base day (Valley chain 1, River chain 2, Coastal chain 5).
# The choice uses the earlier day's observed loads only. Inputs: prepare m6; runtime m4.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_multimodal_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
P=$R/bin/metroflow-qim-mm-prepare.m6
B=${QIM_BIN:-$R/bin/metroflow-qim-run.m4}
O=$R/v7
I=$R/inputs_exp
mkdir -p $O
sha256sum $B $P > $O/binary.sha256
gen() { # case manifest label chain
  local f=$I/$3.arterial-targeted$4.mm.json
  rm -f $f
  $P $WT $WT/scenarios/v1/release_matrix.json $1 $2 arterial-targeted:$4 $f > $f.summary.json 2> $f.err; echo "$3 targeted $4 exit $?"
}
gen valley_weekday_s7 $OLDM/valley_weekday_s7.dt5.json base 1
gen river_weekday_s17 $OLDM/river_weekday_s17.dt5.json river 2
gen coastal_weekend_s41 $OLDM/coastal_weekend_s41.dt5.json coastal 5
AT=25200,28800,43200,63000
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=$AT METROFLOW_QIM_ACCESS_OUT=$O/$1.access.json METROFLOW_QIM_MM_TRIPS=$O/$1.mmtrips.csv" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
run valley_mm_targeted1 $OLDM/valley_weekday_s7.dt5.json "kinematic-wave;mm=$I/base.arterial-targeted1.mm.json"
run river_mm_targeted2 $OLDM/river_weekday_s17.dt5.json "kinematic-wave;mm=$I/river.arterial-targeted2.mm.json"
run coastal_mm_targeted5 $OLDM/coastal_weekend_s41.dt5.json "kinematic-wave;mm=$I/coastal.arterial-targeted5.mm.json"
echo done > $O/lane_v7.done
