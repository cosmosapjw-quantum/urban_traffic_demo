#!/usr/bin/env bash
# Multimodal inputs for one case and manifest: all service candidates (+ bridge_urban variant).
# usage: prep_inputs.sh CASE MANIFEST OUTDIR [bridge_urban]
set -u
WT=/home/cosmosapjw/metroflow_qim_multimodal_20261202
RAW=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
BIN=${MM_PREP_BIN:-$WT/target/release/metroflow-qim-mm-prepare}
CASE=$1; MAN=$2; OUT=$3; OPT=${4:-}
mkdir -p $OUT
for S in none original24 k12paired48 arterial-base arterial-high; do
  F=$OUT/$CASE.$S${OPT:+.$OPT}.mm.json
  rm -f $F
  $BIN $WT $WT/scenarios/v1/release_matrix.json $CASE $MAN $S $F $OPT > $F.summary.json 2> $F.err
  echo "$S exit $?"
done
