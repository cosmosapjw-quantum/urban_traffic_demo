#!/usr/bin/env bash
# Run a list of specs for one city sequentially.
# Usage: batch_city.sh OUTDIR CITY DT "SPEC1|LABEL1" "SPEC2|LABEL2" ...
set -u
OUT=$1; CITY=$2; DT=$3; shift 3
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
case $CITY in
  valley) M=valley_weekday_s7;;
  river) M=river_weekday_s17;;
  coastal) M=coastal_weekend_s41;;
esac
MAN=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests/$M.dt10.json
if [ "$DT" != "10" ]; then MAN=$RAW/manifests/$M.dt$DT.json; fi
for item in "$@"; do
  SPEC=${item%%|*}; LAB=${item##*|}
  $RAW/run_qim.sh $OUT ${CITY}_dt${DT}_$LAB $MAN "$SPEC" "${DIGESTS:-25200,30000,43200,86400}"
done
echo done > $OUT/${CITY}_dt${DT}.batchdone
