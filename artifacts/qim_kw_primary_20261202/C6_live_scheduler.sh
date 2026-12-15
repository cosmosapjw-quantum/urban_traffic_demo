#!/usr/bin/env bash
# Same-input transport, open-visit restart and rejected clock/source controls.
set -euo pipefail
prior=$(realpath "${1:?prior QIM executable}")
cand=$(realpath "${2:?candidate QIM executable}")
city=$(realpath "${3:?directory containing epoch-zero manifest and mm}")
out=$(realpath -m "${4:?fresh results directory}")
mkdir "$out"
m=$city/manifest_0.dt5.json
pass="kinematic-wave;admit=offer;wait_clock=offer;mm=$city/mm_0.json"
live="$pass;transfers=live"
native() { env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 prlimit --as=8589934592 -- "$@"; }
day() {
    local bin=$1 spec=$2 name=$3
    env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 METROFLOW_QIM_ACCESS_OUT="$out/$name.access.json" \
        /usr/bin/time -f '%e %U %S %M' -o "$out/$name.resources" prlimit --as=8589934592 -- \
        "$bin" "$m" 86400 "$out/$name.day.json" 28800,43200,86400 "$spec" > "$out/$name.log" 2>&1
}
invalid() {
    local label=$1 msg=$2
    shift 2
    if native "$@" > "$out/$label.log" 2>&1; then echo "unexpected success for $label" >&2; return 1; fi
    grep -F "$msg" "$out/$label.log" >/dev/null
}
sha256sum "$prior" "$cand" "$m" "$city/mm_0.json" > "$out/inputs.sha256"
day "$cand" "$live" live
native "$cand" --save "$m" 28800 "$live" "$out/live.qim" "$out/save.json" > "$out/save.log"
native "$cand" --resume "$m" "$out/live.qim" 86400 "$live" "$out/resume.json" > "$out/resume.log"
jq -e '.state_census.multimodal_persons_by_state.open_visits>0' "$out/save.json" > /dev/null
cmp <(jq -c '.state_digests[-1].sha256,.multimodal,.persons,.vehicles' "$out/live.day.json") \
    <(jq -c '.state_digests[-1].sha256,.multimodal,.persons,.vehicles' "$out/resume.json")
cmp <(jq -c '.state_digests[0].sha256' "$out/live.day.json") <(jq -c .sha256 "$out/save.json")
invalid wrong-law 'selected scheduler version' "$cand" --resume "$m" "$out/live.qim" 86400 "$pass" "$out/invalid.json"
jq '. + {source_binding_probe:"equal dimensions, changed manifest"}' "$m" > "$out/changed.json"
invalid wrong-source 'live checkpoint manifest' "$cand" --resume "$out/changed.json" "$out/live.qim" 86400 "$live" "$out/invalid.json"
invalid backward 'finite, forward and aligned' "$cand" --resume "$m" "$out/live.qim" 20000 "$live" "$out/invalid.json"
invalid off-grid 'finite, forward and aligned' "$cand" --save "$m" 1 "$live" "$out/invalid.qim" "$out/invalid.json"
test ! -e "$out/invalid.qim" && test ! -e "$out/invalid.json"
day "$prior" "$pass" prior
day "$cand" "$pass" disabled
cmp "$out/prior.access.json" "$out/disabled.access.json"
cmp <(jq -c '.state_digests,.multimodal,.persons,.vehicles' "$out/prior.day.json") \
    <(jq -c '.state_digests,.multimodal,.persons,.vehicles' "$out/disabled.day.json")
jq -e '.multimodal.counters.live_transfers | .boardings_ready_after_open>0 and .lag_max<=5.000000001' "$out/live.day.json" > /dev/null
echo "matched days, open-visit restart, source/clock/mode errors verified"
