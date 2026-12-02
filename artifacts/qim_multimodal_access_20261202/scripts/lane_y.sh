#!/usr/bin/env bash
# Review repairs (qim-mm-v3 with the one-to-all fix, binary m9): rerun every multimodal run. Usage: lane_y.sh valley|restart|cities|luti|ref
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_multimodal_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
RTM=/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests
B=$R/bin/metroflow-qim-run.m9
P=$R/bin/metroflow-qim-mm-prepare.m9
L=$R/bin/metroflow-qim-luti-step.m9
O=$R/y
I=$R/inputs_exp
mkdir -p $O
sha256sum $B $P $L > $O/binary.sha256
AT=25200,28800,43200,63000
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=$AT METROFLOW_QIM_ACCESS_OUT=$O/$1.access.json METROFLOW_QIM_MM_TRIPS=$O/$1.mmtrips.csv METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1,44" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
restart() { # label manifest spec at_s
  cd $WT
  rm -f $O/$1.state $O/$1.save.json $O/$1.resume.json
  env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/$1.save.time prlimit --as=8589934592 -- $B --save $2 $4 "$3" $O/$1.state $O/$1.save.json > $O/$1.save.stdout 2> $O/$1.save.stderr
  echo $? > $O/$1.save.exit
  env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/$1.resume.time prlimit --as=8589934592 -- $B --resume $2 $O/$1.state 86400 "$3" $O/$1.resume.json > $O/$1.resume.stdout 2> $O/$1.resume.stderr
  echo $? > $O/$1.resume.exit
}
BASE=$OLDM/valley_weekday_s7.dt5.json
TH=$OLDM/valley_weekday_s7.bottleneck_thru10.dt5.json
D2=$RTM/valley_weekday_s7.bottleneck_thru10_crossing2.dt5.json
CL=$R/manifests/valley_weekday_s7.bridge_closure.dt5.json
FIX="kinematic-wave"
DYN="kinematic-wave;routing=dynamic"
case $1 in
valley)
  for S in none original24 k12paired48 arterial-base arterial-high; do run mm_$S $BASE "$FIX;mm=$I/base.$S.mm.json"; done
  run mm_arterial-base_bridge $BASE "$FIX;mm=$I/base.arterial-base.bridge_urban.mm.json"
  run mm_arterial-high_bridge $BASE "$FIX;mm=$I/base.arterial-high.bridge_urban.mm.json"
  run mm_targeted1 $BASE "$FIX;mm=$I/base.arterial-targeted1.mm.json"
  run B_mm $TH "$FIX;mm=$I/thru10.arterial-high.mm.json"
  run C_mm $TH "$DYN;mm=$I/thru10.arterial-high.mm.json"
  run D2_mm $D2 "$DYN;mm=$I/crossing2.arterial-high.mm.json"
  run CLfix_mm $CL "$FIX;mm=$I/closure.arterial-high.mm.json"
  run CLdyn_mm $CL "$DYN;mm=$I/closure.arterial-high.mm.json"
  ;;
restart)
  restart RS_base $BASE "$FIX;mm=$I/base.arterial-high.mm.json" 30600
  restart RS_base_lowcap $BASE "$FIX;mm=$I/base.arterial-base.mm.json" 30600
  restart RS_closure $CL "$DYN;mm=$I/closure.arterial-high.mm.json" 27000
  ;;
cities)
  for S in none original24 arterial-base arterial-high; do
    run river_mm_$S $OLDM/river_weekday_s17.dt5.json "$FIX;mm=$I/river.$S.mm.json"
    run coastal_mm_$S $OLDM/coastal_weekend_s41.dt5.json "$FIX;mm=$I/coastal.$S.mm.json"
  done
  run river_mm_targeted2 $OLDM/river_weekday_s17.dt5.json "$FIX;mm=$I/river.arterial-targeted2.mm.json"
  run coastal_mm_targeted5 $OLDM/coastal_weekend_s41.dt5.json "$FIX;mm=$I/coastal.arterial-targeted5.mm.json"
  ;;
luti)
  LU=$R/luti_y_valley_high
  rm -rf $LU
  cd $WT
  $L $WT $WT/scenarios/v1/release_matrix.json valley_weekday_s7 $O/mm_arterial-high.access.json 28800 $LU > $O/luti.stdout 2> $O/luti.stderr; echo $? > $O/luti.exit
  f=$I/epoch1y.arterial-high.mm.json
  rm -f $f
  $P $WT $WT/scenarios/v1/release_matrix.json valley_weekday_s7 $LU/next_manifest.dt5.json arterial-high $f lineage=$LU/summary.json,$BASE > $f.summary.json 2> $f.err; echo "prepare exit $?"
  run epoch1_mm_arterial-high $LU/next_manifest.dt5.json "$FIX;mm=$f"
  QIM_BIN=$B $R/run_qim.sh $O epoch1_ref $LU/next_manifest.dt5.json "$FIX" $DIG
  ;;
ref)
  QIM_BIN=$B $R/run_qim.sh $O A_ref $BASE "$FIX" $DIG
  ;;
esac
echo done > $O/lane_y_$1.done
