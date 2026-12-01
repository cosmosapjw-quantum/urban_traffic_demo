#!/usr/bin/env bash
# Multimodal inputs of the Valley experiment manifests (dt 5 s) and of the River and Coastal baselines.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_multimodal_20261202
P=${MM_PREP_BIN:-$R/bin/metroflow-qim-mm-prepare.m1}
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
RTM=/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests
M=$R/manifests
I=$R/inputs_exp
mkdir -p $I $M
python3 $R/scripts/make_closure_dt5.py
gen() { # case manifest label service [option]
  local f=$I/$3.$4${5:+.$5}.mm.json
  rm -f $f
  $P $WT $WT/scenarios/v1/release_matrix.json $1 $2 $4 $f ${5:-} > $f.summary.json 2> $f.err; echo "$3 $4 ${5:-} exit $?"
}
for S in none original24 k12paired48 arterial-base arterial-high; do gen valley_weekday_s7 $OLDM/valley_weekday_s7.dt5.json base $S; done
gen valley_weekday_s7 $OLDM/valley_weekday_s7.dt5.json base arterial-base bridge_urban
gen valley_weekday_s7 $OLDM/valley_weekday_s7.dt5.json base arterial-high bridge_urban
for S in arterial-base arterial-high original24; do
  gen valley_weekday_s7 $OLDM/valley_weekday_s7.bottleneck_thru10.dt5.json thru10 $S
  gen valley_weekday_s7 $RTM/valley_weekday_s7.bottleneck_thru10_crossing2.dt5.json crossing2 $S
  gen valley_weekday_s7 $M/valley_weekday_s7.bridge_closure.dt5.json closure $S
done
for S in none original24 arterial-base arterial-high; do
  gen river_weekday_s17 $OLDM/river_weekday_s17.dt5.json river $S
  gen coastal_weekend_s41 $OLDM/coastal_weekend_s41.dt5.json coastal $S
done
echo done > $I/inputs.done
