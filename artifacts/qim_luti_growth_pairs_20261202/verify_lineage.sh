#!/usr/bin/env bash
# Validate each arm's declared identity and continuity. Output one compact JSON receipt per day.
set -euo pipefail
if (( $# != 1 )); then echo "usage: verify_lineage.sh CAMPAIGN_DIR" >&2; exit 2; fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
d=$(realpath "$1")
cd "$d"
sha() { sha256sum "$1" | cut -d' ' -f1; }
engine_sha=$(head -n 1 inputs.sha256 | cut -d' ' -f1)
# A subsequent build may replace target/release, or a restored archive may live on another host.
# Verify the measured bytes using their retained content address in either case.
while read -r digest path; do
    if [[ -f "$path" ]] && [[ $(sha "$path") == "$digest" ]]; then continue; fi
    case "$path" in
        */metroflow-qim-run|*/metroflow-qim-luti) candidate="$(dirname "$d")/measurement_binaries/$digest" ;;
        */scenarios/v1/release_matrix.json) candidate="$root/scenarios/v1/release_matrix.json" ;;
        *) exit 1 ;;
    esac
    [[ -f "$candidate" && $(sha "$candidate") == "$digest" ]] || { echo "missing measured input $digest" >&2; exit 1; }
done < inputs.sha256
snapshot_fixed='del(.identity,.requested_population,.unplaced_residents)|.blocks |= map(del(.residents,.housing_capacity))'
mm_fixed='del(.identity,.city_identity,.manifest_static_identity,.lineage,.service.residents_within_s)'
manifest_fixed='del(.static.identity,.static.city_identity,.static.schedule_identity,.static.intrazonal_laws,.static.activities,.calendar.city_identity,.calendar.homes,.calendar.targets,.calendar.schedule_identity)|.calendar.config[0]=0'
check_same() {
    local filter=$1 a=$2 b=$3
    cmp -s <(jq -cS "$filter" "$a") <(jq -cS "$filter" "$b") || { echo "unexpected policy/network difference in $b" >&2; exit 1; }
}
config=$(jq -cS . config.json)
for n in 0 1 2 3 4 5; do
    state="state_$n.json"; manifest="manifest_$n.dt5.json"; mm="mm_$n.json"
    access="access_$n.json"; day="day_$n.json"; snap="snapshot_$n.json"
    for f in "$state" "$manifest" "$mm" "$access" "$day" "$snap"; do test -s "$f"; done
    check_same "$snapshot_fixed" snapshot_0.json "$snap"
    check_same "$mm_fixed" mm_0.json "$mm"
    check_same "$manifest_fixed" manifest_0.dt5.json "$manifest"
    manifest_sha=$(sha "$manifest")
    jq -ne --argjson n "$n" --argjson cfg "$config" --arg mh "$manifest_sha" --arg bin "$engine_sha" \
        --slurpfile s "$state" --slurpfile m "$manifest" --slurpfile mm "$mm" --slurpfile a "$access" --slurpfile d "$day" --slurpfile snap "$snap" '
        $s[0] as $s | $m[0] as $m | $mm[0] as $mm | $d[0] as $d | $a[0].binding as $b |
        $s.epoch==$n and ($s.chain|length)==$n and ($s.config|contains($cfg)) and
        $snap[0].identity==$s.city_identity and $m.calendar.city_identity==$s.run_city_identity and
        $b.city_identity==$s.run_city_identity and $b.manifest_static_identity==$s.manifest_static_identity and
        $m.static.identity==$s.manifest_static_identity and $mm.manifest_static_identity==$m.static.identity and
        $mm.identity==$s.mm_identity and $mm.city_identity==$b.city_identity and $mm.case==$cfg.case and
        $mm.service.id=="arterial-high" and $d.multimodal.input_identity==$mm.identity and
        $d.executable_sha256==$bin and $d.manifest_sha256==$mh and $d.run_spec==("kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;admit=offer;mm="+$mm.identity) and
        (if $n==0 then $s.run_spec=="" else $d.run_spec==($s.run_spec+";mm="+$mm.identity) end) and
        (([$m.calendar.targets[][3]]|add) as $target | $d.integerization as $z |
        (($target-$d.calendar_totals_fluid[0]/2)|fabs)<1e-5 and
        (($target-$z.car_person_mass_fluid-$z.internal_person_mass_fluid-$z.unsupported_person_mass_fluid)|fabs)<1e-5 and
        $a[0].full.totals.requested==($z.car_persons_integer+$z.internal_persons_integer+$z.unsupported_persons_integer+$z.bus_persons_integer)) and
        $d.run_spec==$b.run_spec and $d.model_identity==$b.model_identity and $d.threads==1 and
        $d.time_s==86400 and $d.steps==17280 and $d.step_s==5 and $b.end_s==86400 and
        [$d.state_digests[].time_s]==[28800,43200,86400] and [$a[0].snapshots[].t]==[25200,28800,43200,63000] and
        (if $n==0 then $mm.lineage==null else $mm.lineage.epochs==$n and ($mm.lineage.chain_sha256|length)==$n and
        $mm.lineage.next_city_identity==$s.city_identity and $mm.lineage.growth_model==("qim-luti-v1:full:"+$cfg.rule) end)
    ' > /dev/null
    if (( n > 0 )); then
        k=$((n-1))
        jq -ne --slurpfile a "state_$k.json" --slurpfile b "$state" --arg h "$(sha "access_$k.json")" '
          $a[0] as $a|$b[0] as $b | $b.chain[:-1]==$a.chain and $b.chain[-1].city_identity==$a.city_identity and
          $b.chain[-1].next_city_identity==$b.city_identity and $b.chain[-1].access_record_sha256==$h' >/dev/null
    fi
    jq -nc --argjson n "$n" --argjson cfg "$config" --arg m "$manifest_sha" --arg mm "$(sha "$mm")" \
        --arg a "$(sha "$access")" --arg s "$(sha "$state")" --arg snap "$(sha "$snap")" --arg day "$(sha "$day")" \
        --arg exe "$engine_sha" --slurpfile d "$day" --slurpfile st "$state" --rawfile res "day_$n.resources" \
        '{case:$cfg.case,rule:$cfg.rule,epoch:$n,snapshot_sha256:$snap,state_sha256:$s,manifest_sha256:$m,mm_sha256:$mm,access_sha256:$a,day_sha256:$day,engine_sha256:$exe,checkpoints:[$d[0].state_digests[].sha256],run_city:$st[0].run_city_identity,wall_user_sys_maxrssKiB:($res|split(" ")|map(tonumber))}'
done
