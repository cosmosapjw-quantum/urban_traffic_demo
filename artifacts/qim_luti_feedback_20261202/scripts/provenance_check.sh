#!/usr/bin/env bash
# Negative provenance tests of the m2 step (copies in a fresh directory; nothing is overwritten):
# (1) a step fed another epoch's access record is refused; (2) a prior-plan step fed another day's
# report is refused; (3) the correct inputs pass. Usage: provenance_check.sh
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
L=$R/bin/metroflow-qim-luti.m2
MAT=$WT/scenarios/v1/release_matrix.json
O=$R/provenance; rm -rf $O; mkdir -p $O
cd $WT
t() { # name campaign n access report expect(ok|refused)
  local D=$O/$1; mkdir -p $D
  for f in $R/luti/$2/*_$3.* $R/luti/$2/manifest_0.dt5.json; do cp -a $f $D/; done
  rm -f $D/state_$(($3+1)).json
  $L step $WT $MAT $D $3 $4 $5 > $D/out 2> $D/err
  local rc=$?
  if [ $rc = 0 ]; then got=ok; else got=refused; fi
  echo "$1 expect=$6 got=$got $(head -c 160 $D/err)"
}
S=$R/luti/pC3_ah
t wrong_access pC3_ah 2 $S/access_1.json "" refused
t right_access pC3_ah 2 $S/access_2.json "" ok
P=$R/luti/pC3_prior_load
t wrong_report pC3_prior_load 2 $P/access_2.json $P/day_3.json refused
t right_report pC3_prior_load 2 $P/access_2.json $P/day_2.json ok
