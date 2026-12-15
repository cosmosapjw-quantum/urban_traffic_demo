#!/usr/bin/env bash
set -euo pipefail
case_id=$1
previous=/home/cosmosapjw/metroflow_qim_q03_time_raw_20261203/$case_id
out=$2/$case_id
engine="$PWD/target/release/metroflow-qim-run"
choice="$PWD/target/release/metroflow-qim-mode-next"
mkdir -p "$out/input"
cp "$previous/choice/manifest.json" "$out/input/manifest.json"
cp "$previous/choice/mm.json" "$out/input/mm.json"
man="$out/input/manifest.json"; mm="$out/input/mm.json"
run() {
    local manifest=$1 sidecar=$2 stem=$3
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_ACCESS_OUT="$stem-access.json" METROFLOW_QIM_CHOICE_OBSERVE=1 METROFLOW_QIM_DEST_OBSERVE=1 /usr/bin/time -f '%e %U %S %M' -o "$stem.resources" timeout 7200 prlimit --as=8589934592 -- "$engine" "$manifest" 86400 "$stem-day.json" 28800,43200,86400 "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;mm=$sidecar" >"$stem.stdout" 2>"$stem.stderr"
}
run "$man" "$mm" "$out/base"
jq -es '.[0]==(.[1]|del(.full.choice_by_purpose_od))' "$previous/next-access.json" "$out/base-access.json" > "$out/legacy_access_match.txt"
jq -es '.[0].state_digests==.[1].state_digests' "$previous/next-day.json" "$out/base-day.json" > "$out/legacy_state_match.txt"
echo "$case_id: previous time-adapted day matched"
env RAYON_NUM_THREADS=1 /usr/bin/time -f '%e %U %S %M' -o "$out/choice.resources" timeout 7200 prlimit --as=8589934592 -- "$choice" destination "$man" "$mm" "$out/base-access.json" "$out/base-day.json" 7200 "$out/choice" > "$out/choice.stdout" 2>"$out/choice.stderr"
jq -es '.[0] as $a | .[1] as $b | ($a.calendar == ($b.calendar|del(.destination_choice)|.schedule_identity=$a.calendar.schedule_identity)) and (($a.static|del(.identity,.schedule_identity))==($b.static|del(.identity,.schedule_identity))) and ($a.calendar.targets==$b.calendar.targets)' "$man" "$out/choice/manifest.json" >"$out/calendar_match.txt"
jq -es '(.[0]|del(.identity,.manifest_static_identity))==(.[1]|del(.identity,.manifest_static_identity,.destination_choice))' "$mm" "$out/choice/mm.json" > "$out/supply_match.txt"
echo "$case_id: native sparse destination choice prepared"
run "$out/choice/manifest.json" "$out/choice/mm.json" "$out/next"
jq -es '.[0] as $a | .[1] as $b | ($a.time_s==86400 and $b.time_s==86400 and $a.calendar_legs==$b.calendar_legs and $a.python_runtime_dependency=="none" and $b.python_runtime_dependency=="none" and all(range(0;3); . as $i|(($a.calendar_totals_fluid[$i]-$b.calendar_totals_fluid[$i])|fabs)<=([1e-9,($a.calendar_totals_fluid[$i]|fabs)*1e-12]|max)))' "$out/base-day.json" "$out/next-day.json" >"$out/physical_match.txt"
jq -es '.[0].full.total_opportunities==.[1].full.total_opportunities and all(.[]; .full.totals|(.requested==(.completed+.unreachable+.unfinished+.unsupported) and .stranded<=.unfinished and .unsupported==0))' "$out/base-access.json" "$out/next-access.json" > "$out/ledger_check.txt"
echo "$case_id: adaptive full day completed and conservation verified"
