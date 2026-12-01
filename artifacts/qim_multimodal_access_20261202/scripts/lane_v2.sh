#!/usr/bin/env bash
# Valley interventions (dt 5 s): through-link bottleneck (thru10 on cell 44, 06:00-10:00), the second
# river crossing (D2) and the announced g10 bridge closure (07:00-12:00), each car-only and with the
# multimodal layer (arterial-high), fixed and dynamic car routes; restart experiments with passengers
# on board and waiting at transfer stops (fresh process, 08:30 and 07:30 inside the closure).
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
RTM=/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests
B=${QIM_BIN:-$R/bin/metroflow-qim-run.m2}
O=$R/v2
I=$R/inputs_exp
mkdir -p $O
sha256sum $B > $O/binary.sha256
AT=25200,28800,43200,63000
DIG=28800,43200,86400
run() { # label manifest spec
  QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=$AT METROFLOW_QIM_ACCESS_OUT=$O/$1.access.json METROFLOW_QIM_TRIP_TABLE=$O/$1.trips.csv METROFLOW_QIM_TRIP_CELLS=0,1,44" \
    $R/run_qim.sh $O $1 $2 "$3" $DIG
}
TH=$OLDM/valley_weekday_s7.bottleneck_thru10.dt5.json
D2=$RTM/valley_weekday_s7.bottleneck_thru10_crossing2.dt5.json
CL=$R/manifests/valley_weekday_s7.bridge_closure.dt5.json
FIX="kinematic-wave"
DYN="kinematic-wave;routing=dynamic"
run B_ref $TH "$FIX"
run C_ref $TH "$DYN"
run D2_ref $D2 "$DYN"
run CLfix_ref $CL "$FIX"
run CLdyn_ref $CL "$DYN"
run B_mm $TH "$FIX;mm=$I/thru10.arterial-high.mm.json"
run C_mm $TH "$DYN;mm=$I/thru10.arterial-high.mm.json"
run D2_mm $D2 "$DYN;mm=$I/crossing2.arterial-high.mm.json"
run CLfix_mm $CL "$FIX;mm=$I/closure.arterial-high.mm.json"
run CLdyn_mm $CL "$DYN;mm=$I/closure.arterial-high.mm.json"
# Restart: save, then resume in a fresh process to the end; compare with the uninterrupted digests.
restart() { # label manifest spec at_s
  cd /home/cosmosapjw/metroflow_qim_multimodal_20261202
  rm -f $O/$1.state $O/$1.save.json $O/$1.resume.json
  env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/$1.save.time prlimit --as=8589934592 -- $B --save $2 $4 "$3" $O/$1.state $O/$1.save.json > $O/$1.save.stdout 2> $O/$1.save.stderr
  echo $? > $O/$1.save.exit
  env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $O/$1.resume.time prlimit --as=8589934592 -- $B --resume $2 $O/$1.state 86400 "$3" $O/$1.resume.json > $O/$1.resume.stdout 2> $O/$1.resume.stderr
  echo $? > $O/$1.resume.exit
}
BASE=$OLDM/valley_weekday_s7.dt5.json
restart RS_base $BASE "$FIX;mm=$I/base.arterial-high.mm.json" 30600
restart RS_base_lowcap $BASE "$FIX;mm=$I/base.arterial-base.mm.json" 30600
restart RS_closure $CL "$DYN;mm=$I/closure.arterial-high.mm.json" 27000
echo done > $O/lane_v2.done
