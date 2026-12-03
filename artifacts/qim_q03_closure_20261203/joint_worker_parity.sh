#!/usr/bin/env bash
set -euo pipefail
raw=/home/cosmosapjw/metroflow_q03_closure_raw_20261203
out="$raw/native_worker_parity"
test ! -e "$out"
mkdir "$out"
for case_id in river_weekday_s17 coastal_weekend_s41 valley_weekday_s7; do
  mkdir "$out/$case_id"
  for arm in scalar1 avx4; do
    if test "$arm" = scalar1; then workers=1; blend=scalar; else workers=4; blend=avx; fi
    /usr/bin/time -f '%e %U %S %M' -o "$out/$case_id/$arm.rusage" /usr/bin/timeout --kill-after=10s 7200 /usr/bin/prlimit --as=8589934592 -- /usr/bin/env RAYON_NUM_THREADS="$workers" METROFLOW_QIM_DEST_BLEND="$blend" "$raw/bin/metroflow-qim-mode-next" joint "$raw/inputs/$case_id/manifest.json" "$raw/inputs/$case_id/mm.json" "$raw/inputs/$case_id/access.json" "$raw/inputs/$case_id/day.json" 7200 "$out/$case_id/$arm" > "$out/$case_id/$arm.stdout" 2> "$out/$case_id/$arm.stderr"
  done
  for name in manifest.json mm.json update.json; do
    cmp "$out/$case_id/scalar1/$name" "$out/$case_id/avx4/$name"
    cmp "$out/$case_id/scalar1/$name" "$raw/parity/$case_id/joint/$name"
  done
done
jq -n --arg bin "$(sha256sum "$raw/bin/metroflow-qim-mode-next" | cut -d' ' -f1)" --arg script "$(sha256sum "$0" | cut -d' ' -f1)" '{schema:"q03_explicit_native_worker_parity_v1",cases:["river_weekday_s17","coastal_weekend_s41","valley_weekday_s7"],arms:[{RAYON_NUM_THREADS:1,METROFLOW_QIM_DEST_BLEND:"scalar"},{RAYON_NUM_THREADS:4,METROFLOW_QIM_DEST_BLEND:"avx"}],processes:6,worker_byte_comparisons:9,canonical_byte_comparisons:9,passed:true,executable_sha256:$bin,script_sha256:$script,speedup_claim:false}' > "$raw/C09_native_worker_parity.json"
cat "$raw/C09_native_worker_parity.json"
