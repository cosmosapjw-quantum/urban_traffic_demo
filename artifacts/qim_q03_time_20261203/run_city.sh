#!/usr/bin/env bash
set -euo pipefail
case_id=$1
raw=/home/cosmosapjw/metroflow_qim_kw_primary_raw_20261202/a_${case_id}/${case_id}
out=$2/$case_id
mkdir -p "$out"
engine="$PWD/target/release/metroflow-qim-run"
choice="$PWD/target/release/metroflow-qim-mode-next"
man="$raw/dt5/manifest.json"
mm="$raw/dt5/mm.json"
run() {
  local manifest=$1 sidecar=$2 stem=$3
  env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_ACCESS_OUT="$stem-access.json" METROFLOW_QIM_CHOICE_OBSERVE=1 /usr/bin/time -f '%e %U %S %M' -o "$stem.resources" timeout 7200 prlimit --as=8589934592 -- "$engine" "$manifest" 86400 "$stem-day.json" 28800,43200,86400 "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=$sidecar" >"$stem.stdout" 2>"$stem.stderr"
}
run "$man" "$mm" "$out/base"
jq -es '.[0]==(.[1]|del(.full.choice_by_purpose_hour))' "$raw/full_0/access_0.json" "$out/base-access.json" > "$out/legacy_access_match.txt"
jq -es '.[0].state_digests==.[1].state_digests' "$raw/full_0/day.json" "$out/base-day.json" > "$out/legacy_state_match.txt"
echo "$case_id: baseline matched"
env RAYON_NUM_THREADS=1 /usr/bin/time -f '%e %U %S %M' -o "$out/choice.resources" timeout 7200 prlimit --as=8589934592 -- "$choice" time "$man" "$mm" "$out/base-access.json" "$out/base-day.json" 7200 "$out/choice" >"$out/choice.stdout" 2>"$out/choice.stderr"
jq -es '.[0] as $a|.[1] as $b| ($a.calendar.targets|map(del(.[1])))==($b.calendar.targets|map(del(.[1]))) and ($a.calendar.profiles == $b.calendar.profiles[:($a.calendar.profiles|length)]) and (($a.calendar|del(.profiles,.targets,.schedule_identity))==($b.calendar|del(.profiles,.targets,.schedule_identity)))' "$man" "$out/choice/manifest.json" >"$out/calendar_match.txt"
echo "$case_id: native choice prepared"
run "$out/choice/manifest.json" "$out/choice/mm.json" "$out/next"
echo "$case_id: adaptive day complete"
