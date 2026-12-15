#!/usr/bin/env bash
# River and Coastal (dt 5 s): car-only reference and the multimodal candidates; Valley census runs with
# the person-trip table (states must equal lane v1's); restart-state census with binary m3 (the
# saved states must equal lane v2's); the next-epoch Valley day after the D08 step.
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
B=${QIM_BIN:-$R/bin/metroflow-qim-run.m3}
O=$R/v3
I=$R/inputs_exp
mkdir -p $O
sha256sum $B > $O/binary.sha256
AT=25200,28800,43200,63000
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=$AT METROFLOW_QIM_ACCESS_OUT=$O/$1.access.json METROFLOW_QIM_MM_TRIPS=$O/$1.mmtrips.csv" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
save() { # label manifest spec at_s
  cd /home/cosmosapjw/metroflow_qim_multimodal_20261202
  rm -f $O/$1.state $O/$1.save.json
  env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $B --save $2 $4 "$3" $O/$1.state $O/$1.save.json > /dev/null 2> $O/$1.save.stderr
  echo $? > $O/$1.save.exit
  rm -f $O/$1.state
}
VB=$OLDM/valley_weekday_s7.dt5.json
run valley_mm_arterial-high_census $VB "kinematic-wave;mm=$I/base.arterial-high.mm.json"
run valley_mm_none_census $VB "kinematic-wave;mm=$I/base.none.mm.json"
save RS_base $VB "kinematic-wave;mm=$I/base.arterial-high.mm.json" 30600
save RS_base_lowcap $VB "kinematic-wave;mm=$I/base.arterial-base.mm.json" 30600
save RS_closure $R/manifests/valley_weekday_s7.bridge_closure.dt5.json "kinematic-wave;routing=dynamic;mm=$I/closure.arterial-high.mm.json" 27000
for C in river:river_weekday_s17 coastal:coastal_weekend_s41; do
  L=${C%%:*}; M=$OLDM/${C#*:}.dt5.json
  run ${L}_ref $M "kinematic-wave"
  for S in none original24 arterial-base arterial-high; do
    run ${L}_mm_$S $M "kinematic-wave;mm=$I/$L.$S.mm.json"
  done
done
run valley_epoch1_ref $R/luti_valley_high/next_manifest.dt5.json "kinematic-wave"
echo done > $O/lane_v3.done
