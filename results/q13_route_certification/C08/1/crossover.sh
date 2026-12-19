#!/bin/bash
# Run one isolated ABBAAB comparison per lane and input. The Rust verifier
# reads the retained outputs and rusage, including process start and transfers.
set -euo pipefail
raw=$(realpath "$1")
q09=$(realpath "$2")
out=$(realpath "$3")
lane=$4
case "$lane" in
    edt) a=base; b=edt ;;
    cuda) a=cand; b=gpu ;;
    coarse|fine) a=base; b=cand ;;
    *) exit 2 ;;
esac
observe() {
    date -Is
    cat /proc/loadavg
    head -1 /proc/stat
    nvidia-smi --query-gpu=utilization.gpu,memory.used --format=csv,noheader,nounits
}
run() (
    set -e
    input=$1
    tag=$2
    mode=$a
    if [[ $tag == *B ]]; then mode=$b; fi
    dir=$out/$lane/$input/$tag
    if [[ -f $dir/complete ]]; then (cd "$dir"; sha256sum -c complete >/dev/null); exit; fi
    mkdir "$dir"
    bin=$raw/q12/bin_$mode
    if [[ $tag == 6P ]]; then bin=${Q13_FINAL_BIN:?}; fi
    observe > "$dir/before"
    unset METROFLOW_EDT_BACKEND METROFLOW_QIM_QUEUE_CERT METROFLOW_QIM_EVENT_FAST
    export RAYON_NUM_THREADS=1
    if [[ $lane == coarse || $lane == fine ]]; then
        ulimit -v 8388608
        src=$q09/input/$input
        exe=$bin/metroflow-qim-run
        export METROFLOW_QIM_QUEUE_CERT=$dir/locks.json METROFLOW_QIM_EVENT_FAST=1
        args=(--threads=1 "$src/closure0.manifest.sparse.json" 86400 "$dir/out.json" 28800,43200,64800,86400 "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;mm=$src/closure0.mm.json")
        sha256sum "$src"/closure0.{manifest.sparse,mm}.json > "$dir/input"
    else
        exe=$bin/metroflow-morph-city
        city=$raw/q11/perf/cities/$input
        args=(fabric-city "$city" "$dir/out.json")
        if [[ $lane == cuda && $tag == *B ]]; then export METROFLOW_EDT_BACKEND=cuda; fi
        sha256sum "$city" > "$dir/input"
    fi
    sha256sum "$exe" > "$dir/exe"
    /usr/bin/time -f '%x %e %U %S %M' -o "$dir/time" timeout 7200 "$exe" "${args[@]}" > "$dir/stdout" 2> "$dir/stderr"
    observe > "$dir/after"
    (cd "$dir"; sha256sum *.json input exe time before after stdout > complete)
)
case "$lane" in
    coarse) inputs=(connected);;
    fine) inputs=(fine-standard);;
    *) mapfile -t inputs < <(git show 0dfbe197:results/q12_perf_gpu_20261215/lane_fabric_gpu.json | jq -r '.rows[]|select(.slot==0)|.item')
       test "${#inputs[@]}" = 13;;
esac
for input in "${inputs[@]}"; do
    mkdir -p "$out/$lane/$input"
    tags=(0A 1B 2B 3A 4A 5B)
    if [[ -n ${Q13_FINAL_BIN:-} ]]; then
        [[ $lane == coarse || $lane == fine ]] || exit 2
        tags=(6P)
    fi
    for tag in "${tags[@]}"; do
        if [[ -z ${Q13_IDLE_CHECK:-} ]]; then run "$input" "$tag"; continue; fi
        slot=$out/$lane/$input/$tag
        while true; do
            if [[ ! -f $slot/complete ]]; then
                probe=$(mktemp -d "$out/.probe-XXXXXXXX")
                while true; do
                    observe > "$probe/before"
                    sleep 20
                    observe > "$probe/after"
                    if "$Q13_IDLE_CHECK" "$probe" idle >> "$out/load.log" 2>&1; then break; fi
                done
                rm "$probe/before" "$probe/after"
                rmdir "$probe"
            fi
            run "$input" "$tag"
            if "$Q13_IDLE_CHECK" "$slot" idle; then break; fi
            dest=$(mktemp -d "$out/contended-$lane-$tag-XXXXXXXX")
            mv "$slot" "$dest/"
            echo "$(date -Is) retained $dest"
        done
    done
done
