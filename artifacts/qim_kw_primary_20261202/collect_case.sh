#!/usr/bin/env bash
# Publish the verified receipt and measured costs. Raw data remain separately hash-addressed.
set -euo pipefail
if (( $# != 2 )); then echo "usage: collect_case.sh SCOPED_CASE_OUTPUT NEW_EVIDENCE_DIRECTORY" >&2; exit 2; fi
out=$(realpath "$1")
dst=$(realpath -m "$2")
case_id=$(jq -er .scope "$out/acceptance.json")
case "$case_id" in river_weekday_s17|coastal_weekend_s41|valley_weekday_s7) ;; *) exit 2 ;; esac
src="$out/$case_id"
cmp <(jq -cS '.cases[0]' "$out/acceptance.json") <(jq -cS . "$src/case_receipt.json")
mkdir "$dst"
cp "$out/acceptance.json" "$dst/acceptance.json"
cp "$out.launch/host-inputs.txt" "$dst/host-inputs.txt"
cp "$out.launch/wall_user_sys_maxrssKiB" "$dst/case.wall_user_sys_maxrssKiB"
for step in full_0 full_1 full_2 refine_10 refine_5 refine_2_5; do
    d="$src/$step"
    if [[ -s "$d/run.execution.json" ]]; then
        jq -c --arg step "$step" '{step:$step,wall_s,exe_sha256:.sha256,address_space_bytes,threads,exit_code,rusage_user_system_maxrss_kib}' \
            "$d/run.execution.json" >> "$dst/operations.jsonl"
    fi
done
for i in 0 1 2; do
    if jq -e --argjson i "$i" '.full_runs[$i].passed==true' "$src/case_receipt.json" >/dev/null; then
        for item in day access; do
            file=day.json
            if [[ $item == access ]]; then file=access_0.json; fi
            hash=$(jq -er --argjson i "$i" --arg key "${item}_sha256" '.full_runs[$i][$key]' "$src/case_receipt.json")
            echo "$hash  $src/full_$i/$file" | sha256sum --status -c -
        done
    fi
done
if jq -e '.restart.passed==true' "$src/case_receipt.json" >/dev/null; then
    hash=$(jq -er '.restart.checkpoint_sha256' "$src/case_receipt.json")
    echo "$hash  $src/state.qim" | sha256sum --status -c -
fi
