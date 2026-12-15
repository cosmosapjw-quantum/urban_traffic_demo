#!/usr/bin/env bash
# Growth-rule sensitivity with the m2 binary (rules A, B, C, C2, C3; exact metrics) on recorded epochs,
# including C3's own trajectory (pC3_ah).
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
L=$R/bin/metroflow-qim-luti.m2
O=$R/perturb_m2
mkdir -p $O
for camp in full_A_o24 pC_ah pC3_ah; do
  for n in 0 1 2 3 4; do
    D=$R/luti/$camp
    [ -f $D/state_$n.json ] && [ -f $D/access_$n.json ] || continue
    for eps in 0.0001 0.001 0.01; do
      $L perturb $D $n $D/access_$n.json $eps 40 >> $O/$camp.jsonl 2>> $O/$camp.err
    done
  done
done
echo done > $O/done
