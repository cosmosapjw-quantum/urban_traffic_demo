#!/usr/bin/env bash
# QIM multimodal round: one run under the product limits (one thread, empty environment, LC_ALL=C,
# address space 8 GiB via prlimit, wall time and RSS from /usr/bin/time -v).
# Usage: run_qim.sh OUTDIR LABEL MANIFEST SPEC [DIGEST_TIMES] [END_S]
# Extra environment for the run (exports, accessibility) via QIM_EXTRA_ENV.
set -u
OUT=$1; LABEL=$2; MAN=$3; SPEC=$4; DIG=${5:-43200,86400}; END=${6:-86400}
RAW=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_multimodal_20261202
BIN=${QIM_BIN:-$RAW/bin/metroflow-qim-run.m1}
mkdir -p $OUT
cd $WT
rm -f $OUT/$LABEL.json
env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 ${QIM_EXTRA_ENV:-} /usr/bin/time -v -o $OUT/$LABEL.time \
  prlimit --as=8589934592 -- $BIN $MAN $END $OUT/$LABEL.json "$DIG" "$SPEC" > $OUT/$LABEL.stdout 2> $OUT/$LABEL.stderr
echo $? > $OUT/$LABEL.exit
