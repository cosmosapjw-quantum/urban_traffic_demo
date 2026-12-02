#!/usr/bin/env bash
# Sequential lag within one city, fixed stocks, supply and service. Optional prior frozen-day cache.
set -euo pipefail
if (( $# < 5 || $# > 6 )); then
  echo 'usage: mode_choice.sh INPUT_CAMPAIGN ENGINE MODE_NEXT ACCESS_AUDIT NEW_OUTPUT [VERIFIED_FROZEN_DIRECTORY]' >&2
  exit 2
fi
src=$(realpath "$1"); engine=$(realpath "$2"); choice=$(realpath "$3"); audit=$(realpath "$4"); out=$(realpath -m "$5")
mkdir "$out"
native() { env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 prlimit --as=8589934592 -- "$@"; }
day() {
  local man=$1 mm=$2 stem=$3
  env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_ACCESS_TIMES=25200,28800,43200,63000 \
    METROFLOW_QIM_ACCESS_OUT="$stem-access.json" /usr/bin/time -f '%e %U %S %M' -o "$stem.resources" \
    prlimit --as=8589934592 -- "$engine" "$man" 86400 "$stem-day.json" 28800,43200,86400 \
    "kinematic-wave;admit=offer;mm=$mm" > "$stem.stdout" 2> "$stem.stderr"
}
manifest="$src/manifest_0.dt5.json"; mm="$src/mm_0.json"
if (( $# == 6 )); then
    base=$(realpath "$6")/base
    jq -e --arg id "$(sha256sum "$engine" | cut -d' ' -f1)" '.executable_sha256==$id' "$base-day.json" > /dev/null
else
    base="$out/base"
    day "$manifest" "$mm" "$base"
fi
cmp "$base-access.json" "$src/access_0.json"
stem=$base
for i in 1 2; do
    next="$out/choice_$i"
    native "$choice" "$manifest" "$mm" "$stem-access.json" "$stem-day.json" 7200 "$next" > "$out/update_$i.log"
    jq -es '.[0] as $old | .[1] as $new | ($old.calendar|del(.modes,.schedule_identity))==($new.calendar|del(.modes,.schedule_identity)) and ($old.static|del(.identity,.schedule_identity))==($new.static|del(.identity,.schedule_identity))' "$manifest" "$next/manifest.json" > /dev/null
    jq -es '.[0] as $old | .[1] as $new | ($old|del(.identity,.manifest_static_identity,.mode_choice))==($new|del(.identity,.manifest_static_identity,.mode_choice))' "$mm" "$next/mm.json" > /dev/null
    prev=$stem; stem="$out/day_$i"; manifest="$next/manifest.json"; mm="$next/mm.json"
    day "$manifest" "$mm" "$stem"
    native "$audit" pair "$prev-access.json" "$stem-access.json" > "$out/contrast_$i.json"
done
sha256sum "$engine" "$choice" "$audit" > "$out/binaries.sha256"
