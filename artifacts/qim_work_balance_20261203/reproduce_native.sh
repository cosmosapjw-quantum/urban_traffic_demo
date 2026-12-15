#!/usr/bin/env bash
# Run in a fresh raw directory. No Python runtime or scientific computation.
set -euo pipefail
prior=$(realpath "${1:?prior Q03 destination raw root}")
engine=$(realpath "${2:?verified historical Rust engine binary}")
balance=$(realpath "${3:?compiled final Rust work-balance binary}")
out=$(realpath -m "${4:?new raw root}")
test ! -e "$out"
mkdir -p "$out/bin"
cp "$engine" "$out/bin/metroflow-qim-run"
cp "$balance" "$out/bin/metroflow-qim-work-balance"
cd "$out"
for c in valley_weekday_s7 river_weekday_s17 coastal_weekend_s41; do
  mkdir -p "$c/input"
  cp "$prior/$c/choice/manifest.json" "$c/input/manifest.json"
  cp "$prior/$c/choice/mm.json" "$c/input/mm.json"
  cp "$prior/$c/next-day.json" "$c/next-day.json"
  cp "$prior/$c/next-access.json" "$c/next-access.json"
  METROFLOW_QIM_BALANCE_SIMD=scalar RAYON_NUM_THREADS=1 "$out/bin/metroflow-qim-work-balance" balance "$out/$c/input/manifest.json" "$out/$c/input/mm.json" "$out/$c/balanced"
  env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_ACCESS_OUT="$out/$c/candidate-access.json" METROFLOW_QIM_CHOICE_OBSERVE=1 METROFLOW_QIM_DEST_OBSERVE=1 /usr/bin/time -f '%e %U %S %M' -o "$c/candidate.resources" timeout 7200 prlimit --as=8589934592 -- "$out/bin/metroflow-qim-run" "$out/$c/balanced/manifest.json" 86400 "$out/$c/candidate-day.json" 28800,43200,86400 "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=$out/$c/balanced/mm.json" >"$c/candidate.stdout" 2>"$c/candidate.stderr"
done
"$out/bin/metroflow-qim-work-balance" audit-run "$out" > "$out/native_summary.json"
