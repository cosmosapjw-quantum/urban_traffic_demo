#!/bin/bash
set -euo pipefail
cd ~/metroflow_akm4_execution_20261130
city="$1"; day="$2"; n="$3"; rep="$4"
case "$city" in valley) src=valley_weekday_s7;; river) src=river_weekday_s17;; coastal) src=coastal_weekend_s41;; *) exit 2;; esac
m=artifacts/akm3_k11_original_preflight_20261130/manifests/$src.dt10.json
tag="$city"_"$day"_n"$n"_r"$rep"
set +e
timeout 300 /usr/bin/time -f '%e %M' -o "$a/C07_$tag.time" prlimit --as=8589934592 -- target/release/metroflow native akm4-e7 run "$m" "$n" "$day" > "$raw/$tag.json" 2> "$a/C07_$tag.stderr"
rc=$?
set -e
printf '%s\n' "$rc" > "$a/C07_$tag.exit"
if test "$rc" = 0;then
 jq -c '{city,weekend,population,geometry_sha256,status,edges:(.geometry.edges|length),scc_links:.geometry.scc_links,alternates:([.geometry.routes[]|select(.alternate!=null)]|length),closed_edges:.geometry.closed_edges,epochs:[.epochs[]|{day,requested:.metrics.requested,completed:.metrics.completed,censored:.metrics.censored,truncated_ticks:.metrics.truncated_ticks,fast_access:[.metrics.access[][0]]|add,activated:(.activated_after|length),physical_sha256,input_sha256,source_od_sha256,road_completed_runs,road_cancelled_runs,road_active_runs,cargo_requested_g,cargo_delivered_g,boundary}]}' "$raw/$tag.json" > "$a/C07_$tag.summary.json"
 cat "$a/C07_$tag.summary.json"
 if test "$rep" = 1;then gzip -n -c "$raw/$tag.json" > "$a/C07_$tag.json.gz"; gzip -dc "$a/C07_$tag.json.gz"|cmp - "$raw/$tag.json";fi
else echo "ARM_FAILED $tag EXIT=$rc";tail -12 "$a/C07_$tag.stderr";fi
