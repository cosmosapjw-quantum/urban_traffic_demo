#!/bin/bash
set -euo pipefail
bin=$1
manifest=$2
out=$3
mkdir "$out"
ulimit -v 8388608
unset METROFLOW_QIM_EVENT_FAST
base='kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7'
for mode in off on; do
    METROFLOW_QIM_TRIP_TABLE="$out/$mode.csv" "$bin" --threads=1 "$manifest" 7200 "$out/$mode.json" 3600,7200 \
        "$base;enroute=$mode;route_spillback=causal" > "$out/$mode.log" 2>&1
done
sha256sum "$bin" "$manifest" "$out"/*.{json,csv}
