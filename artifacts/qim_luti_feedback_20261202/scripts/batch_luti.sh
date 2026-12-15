#!/usr/bin/env bash
# Run LUTI campaigns from a list file (lines: NAME CONFIG EPOCHS LAW) with P parallel lanes.
# Usage: batch_luti.sh LIST [P]
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
LIST=$1; P=${2:-3}
grep -v '^#' $LIST | grep -v '^$' | xargs -P $P -L 1 bash -c 'R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202; $R/lane_luti.sh $0 $R/luti/cfg/$1 $2 $3 > $R/luti/$0.log 2>&1'
echo done > $LIST.done
