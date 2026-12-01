#!/usr/bin/env bash
# QIM follow-up single run under the product limits: one thread, empty environment,
# LC_ALL=C, address space 8 GiB (prlimit), wall/RSS from /usr/bin/time -v.
# Usage: run_qim.sh OUTDIR LABEL MANIFEST SPEC [DIGEST_TIMES] [END_S]
set -u
OUT=$1; LABEL=$2; MAN=$3; SPEC=$4; DIG=${5:-43200,86400}; END=${6:-86400}
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
BIN=${QIM_BIN:-/home/cosmosapjw/metroflow_qim_followup_raw_20261202/bin/metroflow-qim-run}
mkdir -p $OUT
cd $WT
rm -f $OUT/$LABEL.json
env -i PATH=/usr/bin:/bin LC_ALL=C ${QIM_EXTRA_ENV:-} /usr/bin/time -v -o $OUT/$LABEL.time \
  prlimit --as=8589934592 -- $BIN $MAN $END $OUT/$LABEL.json "$DIG" "$SPEC" > $OUT/$LABEL.stdout 2> $OUT/$LABEL.stderr
echo $? > $OUT/$LABEL.exit
