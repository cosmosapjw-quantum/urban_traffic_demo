#!/usr/bin/env bash
# Rebuild the compact scientific run receipts after the campaigns finish.
set -euo pipefail
if (( $# != 2 )); then echo "usage: collect_runs.sh RAW NEW_RECEIPT_DIR" >&2; exit 2; fi
raw=$(realpath "$1")
dst=$(realpath -m "$2")
here=$(cd "$(dirname "$0")" && pwd -P)
mkdir "$dst"
for arm in c3_valley b_valley c3_river b_river c3_coastal b_coastal; do
    "$here/verify_lineage.sh" "$raw/$arm" > "$dst/$arm.jsonl"
done
for city in valley river coastal; do
    arm="$raw/c3_$city"
    replay="$raw/repeat_$city"
    cmp "$arm/access_0.json" "$replay/access_0.json"
    cmp <(jq -ce '{digests:[.state_digests[].sha256],run_spec,manifest_sha256,executable_sha256}' "$arm/day_0.json") \
        <(jq -ce '{digests:[.state_digests[].sha256],run_spec,manifest_sha256,executable_sha256}' "$replay/day_0.json")
    jq -nc --arg city "$city" --arg hash "$(sha256sum "$replay/access_0.json" | cut -d' ' -f1)" \
        --arg day_hash "$(sha256sum "$replay/day_0.json" | cut -d' ' -f1)" --rawfile timing "$replay/day_0.resources" \
        --slurpfile day "$replay/day_0.json" '{city:$city,access_sha256:$hash,day_sha256:$day_hash,
        checkpoints:[$day[0].state_digests[].sha256],engine_sha256:$day[0].executable_sha256,
        wall_user_sys_maxrssKiB:($timing|split(" ")|map(tonumber))}' >> "$dst/replays.jsonl"
done
for city in valley river coastal; do
    for name in manifest_0.dt5.json mm_0.json snapshot_0.json access_0.json; do
        cmp "$raw/b_$city/$name" "$raw/c3_$city/$name"
    done
done
