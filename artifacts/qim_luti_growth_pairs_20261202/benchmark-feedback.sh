#!/usr/bin/env bash
# Run from repository root, after building metroflow-qim-feedback-control in release.
# Writes benchmark outputs to a new directory. Archival Python only supplies the comparison oracle.
set -euo pipefail
raw=${1:?usage: benchmark-feedback.sh LUTI_DIR NEW_OUTPUT_DIR}
out=${2:?output directory required}
mkdir "$out"
out=$(realpath "$out")
bin=${METROFLOW_NATIVE_BIN_DIR:-target/release}/metroflow-qim-feedback-control
oracle="$out/oracle.py"
git show 4c3e3b6f:artifacts/qim_luti_feedback_20261202/scripts/feedback_control.py > "$oracle"
cases=(pC3_ah pC3_ah_bridge pC3_ah_thru10 pC3_ah_thru10_cross2 pC3_ah_x5 pC3_prior_load)
printf 'round\tmode\twall_s\tuser_s\tsystem_s\tmax_rss_KiB\n' > "$out/timings.tsv"
measure() {
    local round=$1 mode=$2
    local -a cmd
    case "$mode" in
        python) cmd=(python3 "$oracle" "$raw" "${cases[@]}");;
        rust1)  cmd=("$bin" scan "$raw" 1 "${cases[@]}");;
        rust4)  cmd=("$bin" scan "$raw" 4 "${cases[@]}");;
    esac
    /usr/bin/time -a -o "$out/timings.tsv" -f "$round\t$mode\t%e\t%U\t%S\t%M" \
        prlimit --as=8589934592 -- "${cmd[@]}" > "$out/$round.$mode"
}
measure 1 python; measure 1 rust1; measure 1 rust4
measure 2 rust4; measure 2 python; measure 2 rust1
measure 3 rust1; measure 3 rust4; measure 3 python
for i in 1 2 3; do
    cmp "$out/1.rust1" "$out/$i.rust1"
    cmp "$out/1.rust1" "$out/$i.rust4"
    cmp "$out/1.python" "$out/$i.python"
done
METROFLOW_NATIVE_BIN_DIR=$(dirname "$bin") python3 artifacts/qim_luti_feedback_20261202/scripts/feedback_control.py "$raw" "${cases[@]}" > "$out/rendered.txt"
cmp "$out/1.python" "$out/rendered.txt"
