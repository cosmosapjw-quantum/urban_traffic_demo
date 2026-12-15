#!/usr/bin/env bash
# G2 restart under active congestion: save at AT_S from a fresh process, resume in another
# fresh process to 86,400 s. Usage: restart_g2.sh OUTDIR LABEL MANIFEST SPEC AT_S
set -u
OUT=$1; LAB=$2; MAN=$3; SPEC=$4; AT=$5
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
BIN=${QIM_BIN:-$RAW/bin/metroflow-qim-run.f3c}
mkdir -p $OUT
cd $WT
rm -f $OUT/${LAB}_state.bin $OUT/${LAB}_save.json $OUT/${LAB}_resume.json
env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $OUT/${LAB}_save.time prlimit --as=8589934592 -- \
  $BIN --save $MAN $AT "$SPEC" $OUT/${LAB}_state.bin $OUT/${LAB}_save.json > $OUT/${LAB}_save.stdout 2>&1
echo $? > $OUT/${LAB}_save.exit
env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $OUT/${LAB}_resume.time prlimit --as=8589934592 -- \
  $BIN --resume $MAN $OUT/${LAB}_state.bin 86400 "$SPEC" $OUT/${LAB}_resume.json > $OUT/${LAB}_resume.stdout 2>&1
echo $? > $OUT/${LAB}_resume.exit
rm -f $OUT/${LAB}_state.bin
echo done > $OUT/${LAB}.done
