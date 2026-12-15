#!/usr/bin/env bash
# Four stock interventions, all built from the same observed Valley day. New output only.
set -euo pipefail
if (( $# != 3 )); then echo "usage: factorial.sh BIN_DIR VALLEY_BASE_CAMPAIGN NEW_OUT" >&2; exit 2; fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
bin=$(realpath "$1")
base=$(realpath "$2")
out=$(realpath -m "$3")
matrix="$root/scenarios/v1/release_matrix.json"
mkdir "$out"
run() {
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 prlimit --as=8589934592 -- "$@"
}
arm() {
    local name=$1 placements=$2 d="$out/$1"
    mkdir "$d"
    jq -n --argjson placements "$placements" '{case:"valley_weekday_s7",adapter:"full",
        rule:"fixed-placement-v1",fixed_placements:$placements,increment:200,service:"arterial-high",
        bridge_urban:false,tie_z:1}' > "$d/config.json"
    run "$bin/metroflow-qim-luti" init "$root" "$matrix" "$d/config.json" "$d"
    for file in manifest_0.dt5.json mm_0.json snapshot_0.json; do cmp "$d/$file" "$base/$file"; done
    run "$bin/metroflow-qim-luti" step "$root" "$matrix" "$d" 0 "$base/access_0.json" "$base/day_0.json"
    run env METROFLOW_QIM_ACCESS_TIMES=25200,28800,43200,63000 METROFLOW_QIM_ACCESS_OUT="$d/access_1.json" \
        "$bin/metroflow-qim-run" "$d/manifest_1.dt5.json" 86400 "$d/day_1.json" 28800,43200,86400 \
        "kinematic-wave;admit=offer;mm=$d/mm_1.json"
    jq -ne --argjson expected "$placements" --slurpfile s "$d/state_1.json" --slurpfile base "$base/state_0.json" \
        --slurpfile m "$d/manifest_1.dt5.json" --slurpfile acc "$d/access_1.json" --slurpfile day "$d/day_1.json" '
        $s[0] as $s | $base[0] as $base |
        $s.epoch==1 and $s.requested_inmigrants==200 and $s.pending==200-([$expected[]]|add//0) and
        ($s.stocks|length)==($base.stocks|length) and
        all(range(0;$s.stocks|length); . as $i | $s.stocks[$i] as $row |
            $row.inmigrants==($expected[$row.id]//0) and ($row|del(.inmigrants))==($base.stocks[$i]|del(.inmigrants))) and
        $s.mm_identity==$day[0].multimodal.input_identity and $acc[0].binding.run_spec==$day[0].run_spec and
        $s.run_city_identity==$m[0].calendar.city_identity and $acc[0].binding.city_identity==$s.run_city_identity and
        $day[0].time_s==86400
        ' > /dev/null
}
arm neither '{}' > "$out/neither.log" 2>&1 & p0=$!
arm only_a '{"64":100}' > "$out/only_a.log" 2>&1 & p1=$!
arm only_b '{"146":100}' > "$out/only_b.log" 2>&1 & p2=$!
arm both '{"64":100,"146":100}' > "$out/both.log" 2>&1 & p3=$!
status=0
for pid in "$p0" "$p1" "$p2" "$p3"; do wait "$pid" || status=1; done
test "$status" = 0
sha256sum "$bin/metroflow-qim-luti" "$bin/metroflow-qim-run" "$matrix" "$base/access_0.json" > "$out/inputs.sha256"
"$bin/metroflow-qim-access-audit" factorial 64 146 \
    "$out/neither/access_1.json" "$out/only_a/access_1.json" \
    "$out/only_b/access_1.json" "$out/both/access_1.json" > "$out/contrasts.json"
