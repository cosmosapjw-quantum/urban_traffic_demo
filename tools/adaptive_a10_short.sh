#!/usr/bin/env bash
# Execute a fixed, hash-bound set of short runs in independent native processes.
# Call with the compiled lib test executable and a fresh output directory.
set -euo pipefail
bin=$(realpath "$1")
out=$(realpath -m "$2")
test ! -e "$out"
mkdir -p "$out"
sha256sum -c results/A10/input.sha256
sha256sum "$bin" >"$out/binary.sha256"
cp results/A10/input.sha256 "$out/fixture.sha256"
set +e
attempt() {
  local case_id=$1 arm=$2 invocation=$3 mode=$4
  local stem="$out/$invocation"
  local resume=()
  if [[ "$mode" == resume ]]; then resume=(A10_RESUME=1); fi
  env -u A10_LEGACY_PREFLIGHT -u A10_RESUME A10_CASE="$case_id" A10_ARM="$arm" A10_OUT="$out" "${resume[@]}" /usr/bin/time -o "$stem.time" -f '%e %U %S %M %x' timeout --kill-after=2s 60s prlimit --as=8589934592 "$bin" adaptive_a10_native_fixture --ignored --nocapture >"$stem.log" 2>&1
  local status=$?
  printf '%s\t%s\n' "$invocation" "$status" >>"$out/exit.tsv"
}
plan=docs/adaptive_routing/PLAN.proposed.json
while read -r case_id family; do
  for arm in A B; do
    if [[ "$family" == F2 && "$arm" == B ]]; then continue; fi
    attempt "$case_id" "$arm" "${case_id}_$arm" run
  done
  if [[ "$case_id" == A10_F6_NOMINAL ]] && awk '$2!=0 {bad=1} END{exit !bad}' "$out/exit.tsv"; then
    echo "A08 nominal dependency failure; later matrix held" >&2
    exit 1
  fi
done < <(jq -r '.experiments.A10.cases[] | [.id,.family_id] | @tsv' "$plan")
while read -r inv src; do
  case_id=${src%_B}
  if [[ -f "$out/${src}.json" && -f "$out/${src}.checkpoint" ]]; then
    attempt "$case_id" B "$inv" resume
  fi
done < <(jq -r '.experiments.A10.continuations[]|[.id,.source_run_id]|@tsv' "$plan")
sha256sum "$bin" | cmp "$out/binary.sha256" -
