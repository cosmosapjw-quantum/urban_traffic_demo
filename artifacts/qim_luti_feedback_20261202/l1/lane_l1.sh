#!/usr/bin/env bash
# L1: offer-time admission (admit=offer) against the birth law. Usage: lane_l1.sh prep|car|mm|events|restart
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
MMR=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
B=$R/bin/metroflow-qim-run.l1
P=$R/bin/metroflow-qim-mm-prepare.l1
O=$R/l1
I=$R/inputs
mkdir -p $O $I
M10=/home/cosmosapjw/metroflow_qim_followup_20261202/artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json
M5=$OLDM/valley_weekday_s7.dt5.json
M25=$OLDM/valley_weekday_s7.dt2.5.json
CL=$MMR/manifests/valley_weekday_s7.bridge_closure.dt5.json
TH=$OLDM/valley_weekday_s7.bottleneck_thru10.dt5.json
MAT=$WT/scenarios/v1/release_matrix.json
DIG=28800,43200,86400
run() { # label manifest spec [extra env]
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0 ${4:-}" $R/run_qim.sh $O $1 $2 "$3" $DIG
}
case $1 in
prep)
  cd $WT
  for d in 10 5 2.5; do
    eval M=\$M${d/./}
    f=$I/valley.dt$d.arterial-high.mm.json
    $P $WT $MAT valley_weekday_s7 $M arterial-high $f > $f.summary.json 2> $f.err; echo "prep dt$d exit $?"
  done
  f=$I/closure.arterial-high.mm.json; $P $WT $MAT valley_weekday_s7 $CL arterial-high $f > $f.summary.json 2> $f.err; echo "prep closure $?"
  f=$I/thru10.arterial-high.mm.json; $P $WT $MAT valley_weekday_s7 $TH arterial-high $f > $f.summary.json 2> $f.err; echo "prep thru10 $?"
  ;;
car)
  for d in 10 5 2.5; do
    eval M=\$M${d/./}
    run car_birth_dt$d $M "kinematic-wave"
    run car_offer_dt$d $M "kinematic-wave;admit=offer"
  done
  ;;
mm)
  for d in 10 5 2.5; do
    eval M=\$M${d/./}
    run mm_birth_dt$d $M "kinematic-wave;mm=$I/valley.dt$d.arterial-high.mm.json"
    run mm_offer_dt$d $M "kinematic-wave;admit=offer;mm=$I/valley.dt$d.arterial-high.mm.json"
  done
  ;;
events)
  run B_birth $TH "kinematic-wave;mm=$I/thru10.arterial-high.mm.json"
  run B_offer $TH "kinematic-wave;admit=offer;mm=$I/thru10.arterial-high.mm.json"
  run CLdyn_birth $CL "kinematic-wave;routing=dynamic;mm=$I/closure.arterial-high.mm.json"
  run CLdyn_offer $CL "kinematic-wave;admit=offer;routing=dynamic;mm=$I/closure.arterial-high.mm.json"
  ;;
restart)
  cd $WT
  S="kinematic-wave;admit=offer;routing=dynamic;mm=$I/closure.arterial-high.mm.json"
  for x in RS_offer; do
    rm -f $O/$x.state $O/$x.save.json $O/$x.resume.json
    env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/$x.save.time prlimit --as=8589934592 -- $B --save $CL 27000 "$S" $O/$x.state $O/$x.save.json > $O/$x.save.stdout 2> $O/$x.save.stderr; echo $? > $O/$x.save.exit
    env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/$x.resume.time prlimit --as=8589934592 -- $B --resume $CL $O/$x.state 86400 "$S" $O/$x.resume.json > $O/$x.resume.stdout 2> $O/$x.resume.stderr; echo $? > $O/$x.resume.exit
  done
  # A birth-law state must not resume under admit=offer (no migration; replay from t = 0).
  SB="kinematic-wave;routing=dynamic;mm=$I/closure.arterial-high.mm.json"
  env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $B --save $CL 27000 "$SB" $O/RS_birth.state $O/RS_birth.save.json > /dev/null 2> $O/RS_birth.save.stderr; echo $? > $O/RS_birth.save.exit
  env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $B --resume $CL $O/RS_birth.state 86400 "$S" $O/RS_cross.resume.json > $O/RS_cross.stdout 2> $O/RS_cross.stderr; echo $? > $O/RS_cross.exit
  ;;
esac
echo done > $O/lane_l1_$1.done
