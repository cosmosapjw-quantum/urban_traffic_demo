#!/bin/bash
# Use the Q10 C04 observation contract in a new output directory.
set -euo pipefail
bin=$(realpath "$1")
input=$(realpath "$2")/input/connected
out=$3
mkdir "$out"
sha256sum "$bin" "$input"/closure0.{manifest.sparse,mm}.json > "$out/inputs.sha256"
base='kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors'
dynamic="$base;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7"
simulate() (
    set -eu
    ulimit -v 8388608
    dir=$out/$1
    mkdir "$dir"
    export METROFLOW_QIM_QUEUE_CERT="$dir/day.locks.json" METROFLOW_QIM_TRIP_TABLE="$dir/trips.csv"
    export METROFLOW_QIM_TRIP_CELLS=3116,3117 METROFLOW_QIM_LINK_TRAJ="$dir/link_traj.json"
    export RAYON_NUM_THREADS=1
    /usr/bin/time -f 'exit=%x wall_s=%e rss_kib=%M' -o "$dir/time" timeout 7200 "$bin" --threads=1 \
        "$input/closure0.manifest.sparse.json" 86400 "$dir/day.json" 28800,43200,64800,86400 \
        "$2;mm=$input/closure0.mm.json" > "$dir/stdout" 2> "$dir/stderr"
    jq -e '.time_s==86400 and .peak_rss_bytes<=8589934592' "$dir/day.json"
    sha256sum "$dir"/{day.json,day.locks.json,trips.csv,link_traj.json} > "$dir/SHA256SUMS"
)
pids=()
simulate fixed "$base" & pids+=($!)
for switch in off on; do
    simulate spillback_enroute_"$switch" "$dynamic;enroute=$switch;route_spillback=causal" & pids+=($!)
    simulate uncontrolled_q08_enroute_"$switch" "$dynamic;enroute=$switch" & pids+=($!)
done
rc=0
for pid in "${pids[@]}"; do wait "$pid" || rc=1; done
sha256sum -c "$out/inputs.sha256"
exit "$rc"
