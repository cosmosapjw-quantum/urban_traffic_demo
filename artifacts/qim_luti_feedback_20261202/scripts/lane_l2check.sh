#!/usr/bin/env bash
# Prior-day plans recomputed with the m2 planner (upgrade cost from the design) on the same base-day
# reports; compared with the plans that were run. Usage: lane_l2check.sh
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
TP=$R/bin/metroflow-qim-transit-plan.m2
O=$R/l2check
mkdir -p $O
for c in valley river coastal; do
  D=$R/l2/$c
  BUD=$(awk '{print $2}' $D/budget.txt)
  for rule in load denied delay marginal; do
    for r in $rule $rule@$BUD; do
      $TP $D/arterial-base.json $D/arterial-base.mm.json "$r" > $O/$c.$r.json 2> $O/$c.$r.err
      new=$(python3 -c "import json;print(json.load(open('$O/$c.$r.json'))['service'])" 2>/dev/null)
      if [ "$r" = "$rule" ]; then old=$(python3 -c "import json;print(json.load(open('$D/plan_$rule.json'))['service'])" 2>/dev/null)
      else old=$(awk -v k="$r" '$1==k{print $2}' $D/plansb.txt); fi
      echo "$c $r old=$old new=$new $([ "$old" = "$new" ] && echo SAME || echo DIFF)"
    done
  done
done
