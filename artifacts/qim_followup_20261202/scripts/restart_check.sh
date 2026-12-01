#!/usr/bin/env bash
# Fresh-process restart check: continuous run vs save at AT_S + resume to END_S.
# Usage: restart_check.sh OUTDIR CITY SPEC LABEL [AT_S]
set -u
OUT=$1; CITY=$2; SPEC=$3; LAB=$4; AT=${5:-30000}
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
BIN=$RAW/bin/metroflow-qim-run
case $CITY in
  valley) M=valley_weekday_s7;; river) M=river_weekday_s17;; coastal) M=coastal_weekend_s41;;
esac
MAN=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests/$M.dt10.json
mkdir -p $OUT
cd $WT
rm -f $OUT/${CITY}_${LAB}_state.bin $OUT/${CITY}_${LAB}_save.json $OUT/${CITY}_${LAB}_resume.json
env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $OUT/${CITY}_${LAB}_save.time prlimit --as=8589934592 -- \
  $BIN --save $MAN $AT "$SPEC" $OUT/${CITY}_${LAB}_state.bin $OUT/${CITY}_${LAB}_save.json > $OUT/${CITY}_${LAB}_save.stdout 2>&1
echo $? > $OUT/${CITY}_${LAB}_save.exit
env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $OUT/${CITY}_${LAB}_resume.time prlimit --as=8589934592 -- \
  $BIN --resume $MAN $OUT/${CITY}_${LAB}_state.bin 86400 "$SPEC" $OUT/${CITY}_${LAB}_resume.json > $OUT/${CITY}_${LAB}_resume.stdout 2>&1
echo $? > $OUT/${CITY}_${LAB}_resume.exit
echo done > $OUT/${CITY}_${LAB}.restartdone
