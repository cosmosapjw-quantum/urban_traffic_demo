#!/usr/bin/env bash
# Run against an existing, native-generated campaign epoch. Use a new output directory.
set -euo pipefail
if (( $# != 4 )); then echo "usage: offer_clock.sh QIM_BIN CAMPAIGN EPOCH NEW_OUT" >&2; exit 2; fi
bin=$(realpath "$1")
campaign=$(realpath "$2")
epoch=$3
out=$(realpath -m "$4")
mkdir "$out"
man="$campaign/manifest_$epoch.dt5.json"
mm="$campaign/mm_$epoch.json"
# Keep observer sampling equal on compared days. Save/resume records carry transport state.
base="kinematic-wave;admit=offer;mm=$mm"
clock="$base;wait_clock=offer"
sha256sum "$bin" "$man" "$mm" > "$out/inputs.sha256"
run() {
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 prlimit --as=8589934592 -- "$bin" "$@"
}
day() {
    local table=$1
    shift
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_TRIP_TABLE="$table" \
        prlimit --as=8589934592 -- "$bin" "$@"
}
day "$out/pass.csv" "$man" 86400 "$out/pass.json" 28800,43200,86400 "$base"
day "$out/offer.csv" "$man" 86400 "$out/offer.json" 28800,43200,86400 "$clock"
run --save "$man" 28800 "$clock" "$out/t28800.qim" "$out/save.json"
run --resume "$man" "$out/t28800.qim" 86400 "$clock" "$out/resume.json"
if run --resume "$man" "$out/t28800.qim" 86400 "$base" "$out/wrong.json" 2>"$out/reject.txt"; then
    echo "wrong accounting clock was accepted" >&2; exit 1
fi
cmp "$out/pass.csv" "$out/offer.csv"
# Independent per-trip witness on this drained day. Each bus leg has one vehicle.
awk -F, 'NR==1 {for(i=1;i<=NF;i++) col[$i]=i; if (!("offered" in col && "entered" in col && "mode" in col)) exit 2; next}
    $(col["mode"])=="2" {e=$(col["entered"]); o=$(col["offered"]); if (tolower(e)=="nan" || tolower(o)=="nan" || e+1e-9<o) exit 3; total+=e-o; n++}
    END {if (!n) exit 4; printf "%.15g\n",total}' "$out/offer.csv" > "$out/bus_wait_s.txt"
grep -Fq 'QIM state road modes differ' "$out/reject.txt"
# Assertions on native receipts. All simulations and ledger updates execute in Rust.
jq -ne --slurpfile a "$out/pass.json" --slurpfile b "$out/offer.json" \
    --argjson trip_wait "$(cat "$out/bus_wait_s.txt")" --slurpfile r "$out/resume.json" --slurpfile s "$out/save.json" '
    def physical: [.persons,.vehicles,.cargo_kg,.freight,.multimodal,.car_travel_time_s,
        .offer_entry_audit,.product,.series_per_minute,[.state_digests[].cells]];
    def same_rest: [.[0],.[1],.[2],.[3],.[5]];
    $a[0] as $a | $b[0] as $b | $r[0] as $r |
    ($a|physical)==($b|physical) and $a.manifest_sha256==$b.manifest_sha256 and
    $b.model_identity!=$a.model_identity and $b.state_digests[0].sha256==$s[0].sha256 and
    $b.state_digests[-1].sha256==$r.state_digests[-1].sha256 and $r.road_totals==$b.road_totals and
    ($a.road_totals|same_rest)==($b.road_totals|same_rest) and
    ($b.road_totals[4]>$a.road_totals[4]) and $b.vehicles.pending_entry==0 and
    (($trip_wait-$b.road_ledger_by_class[2][2])|fabs)<1e-6 and
    ((($b.road_totals[4]-$a.road_totals[4])+($b.road_totals[6]-$a.road_totals[6]))|fabs)<1e-6
    '
sha256sum -c "$out/inputs.sha256"
