#!/usr/bin/env bash
# L2b: the four rules under one equal bus-km budget (half of the arterial-high increment over arterial-base).
# Usage: lane_l2b.sh valley|river|coastal
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
OLDM=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
B=$R/bin/metroflow-qim-run.l3
P=$R/bin/metroflow-qim-mm-prepare.l3
TP=$R/bin/metroflow-qim-transit-plan.l3
MAT=$WT/scenarios/v1/release_matrix.json
O=$R/l2/$1
case $1 in
valley) CASE=valley_weekday_s7; M=$OLDM/valley_weekday_s7.dt5.json ;;
river) CASE=river_weekday_s17; M=$OLDM/river_weekday_s17.dt5.json ;;
coastal) CASE=coastal_weekend_s41; M=$OLDM/coastal_weekend_s41.dt5.json ;;
esac
BUD=$(python3 -c "import json;b=json.load(open('$O/arterial-base.mm.json.summary.json'))['bus_km'];h=json.load(open('$O/arterial-high.mm.json.summary.json'))['bus_km'];print(round((h-b)/2,1))")
echo "budget $BUD" > $O/budget.txt
for rule in load denied delay marginal; do
  $TP $O/arterial-base.json $O/arterial-base.mm.json "$rule@$BUD" > $O/planb_$rule.json 2> $O/planb_$rule.err || continue
  svc=$(python3 -c "import json;print(json.load(open('$O/planb_$rule.json'))['service'])")
  echo "$rule@$BUD $svc" >> $O/plansb.txt
  f=$O/priorb_$rule.mm.json
  [ -f $f ] || (cd $WT && $P $WT $MAT $CASE $M "$svc" $f > $f.summary.json 2> $f.err)
  [ -f $O/priorb_$rule.exit ] && [ "$(cat $O/priorb_$rule.exit)" = 0 ] || QIM_BIN=$B $R/run_qim.sh $O priorb_$rule $M "kinematic-wave;admit=offer;mm=$f" 43200,86400
done
echo done > $O/doneb
