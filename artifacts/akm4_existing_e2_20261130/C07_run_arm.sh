#!/bin/bash
set -euo pipefail
cd ~/metroflow_akm4_execution_20261130
case="$1";arm="$2";tag="$case"_"$arm"
set +e
timeout 300 /usr/bin/time -f '%e %M' -o "$a/C07_$tag.time" prlimit --as=6442450944 -- target/release/metroflow native akm4-e2 run . "$case" "$arm" > "$raw/$tag.json" 2> "$a/C07_$tag.stderr"
rc=$?
set -e
printf '%s\n' "$rc" > "$a/C07_$tag.exit"
echo "E2 $tag EXIT=$rc"
if test "$rc" = 0;then
 jq -c '{case,arm,background_runs,links,road_run_counts,modes,ground:{rows:(.ground.rows|length),atom_occurrences:.ground.atom_occurrences,max_arrival_s:.ground.max_arrival_s,completed_leg_q:.ground.completed_leg_q},original:{reserved_q:.original.reserved_q,boarded_q:.original.boarded_q,completed_outward_q:.original.completed_outward_q},bus_residual,added_runs:(.added_runs|length),added_owners:(.added_owners|length),overlap:.registry.overlap_removed_q,cargo:(.cargo|del(.rows))}' "$raw/$tag.json" > "$a/C07_$tag.summary.json"
 cat "$a/C07_$tag.summary.json"
 gzip -n -c "$raw/$tag.json" > "$a/C07_$tag.json.gz"
 gzip -dc "$a/C07_$tag.json.gz"|cmp - "$raw/$tag.json"
else tail -12 "$a/C07_$tag.stderr";fi
