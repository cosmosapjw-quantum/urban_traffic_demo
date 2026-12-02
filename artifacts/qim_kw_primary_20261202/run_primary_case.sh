#!/usr/bin/env bash
# Run one complete native acceptance case in a new directory; preserve failed attempts.
set -euo pipefail
if (( $# != 4 )); then echo "usage: run_primary_case.sh ROOT PINNED_BIN_DIR CASE NEW_OUTPUT" >&2; exit 2; fi
root=$(realpath "$1")
bins=$(realpath "$2")
case_id=$3
out=$(realpath -m "$4")
case "$case_id" in valley_weekday_s7|river_weekday_s17|coastal_weekend_s41) ;; *) exit 2 ;; esac
test ! -e "$out"
mkdir "$out.launch"
{
    uname -srmo
    lscpu | rg 'Model name:|^CPU\(s\):|Core\(s\) per socket:|Thread\(s\) per core:'
    rg '^(MemTotal|MemAvailable|SwapFree):' /proc/meminfo
    cat /proc/loadavg
    git -C "$root" rev-parse HEAD
    sha256sum "$root/docs/qim/PLAN.json" "$root/scenarios/v1/release_matrix.json" \
        "$bins"/metroflow "$bins"/metroflow-{qim-run,qim-mm-prepare,frozen-prepare,qim-access-audit}
} > "$out.launch/host-inputs.txt"
set +e
env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 /usr/bin/time -f '%e %U %S %M' -o "$out.launch/wall_user_sys_maxrssKiB" \
    "$bins/metroflow" --bin-dir "$bins" qim-acceptance --root "$root" --out "$out" --case "$case_id" \
    > "$out.launch/stdout" 2> "$out.launch/stderr"
status=$?
set -e
echo "$status" > "$out.launch/exit_code"
test -s "$out/acceptance.json"
jq -ce '{scope,status,release_accepted,full_runs:.cases[0].full_runs,refinement:.cases[0].refinement.passed,restart:.cases[0].restart.passed}' "$out/acceptance.json"
exit "$status"
