#!/usr/bin/env bash
# L2: prior-day line selection rules on the same city and demand. Usage: lane_l2.sh valley|river|coastal
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
B=$R/bin/metroflow-qim-run.l2
P=$R/bin/metroflow-qim-mm-prepare.l2
TP=$R/bin/metroflow-qim-transit-plan.l2
MAT=$WT/scenarios/v1/release_matrix.json
O=$R/l2/$1
mkdir -p $O
case $1 in
valley) CASE=valley_weekday_s7; M=$OLDM/valley_weekday_s7.dt5.json ;;
river) CASE=river_weekday_s17; M=$OLDM/river_weekday_s17.dt5.json ;;
coastal) CASE=coastal_weekend_s41; M=$OLDM/coastal_weekend_s41.dt5.json ;;
esac
SPEC="kinematic-wave;admit=offer"
prep() { # service out
  [ -f $2 ] || (cd $WT && $P $WT $MAT $CASE $M "$1" $2 > $2.summary.json 2> $2.err)
}
run() { # label mm
  QIM_BIN=$B $R/run_qim.sh $O $1 $M "$SPEC;mm=$2" 43200,86400
}
for s in arterial-base arterial-high; do
  prep $s $O/$s.mm.json
  [ -f $O/$s.exit ] && [ "$(cat $O/$s.exit)" = 0 ] || run $s $O/$s.mm.json
done
for rule in load denied delay marginal; do
  $TP $O/arterial-base.json $O/arterial-base.mm.json $rule > $O/plan_$rule.json 2> $O/plan_$rule.err || continue
  svc=$(python3 -c "import json;print(json.load(open('$O/plan_$rule.json'))['service'])")
  echo "$rule $svc" >> $O/plans.txt
  f=$O/prior_$rule.mm.json
  prep "$svc" $f
  [ -f $O/prior_$rule.exit ] && [ "$(cat $O/prior_$rule.exit)" = 0 ] || run prior_$rule $f
done
echo done > $O/done
