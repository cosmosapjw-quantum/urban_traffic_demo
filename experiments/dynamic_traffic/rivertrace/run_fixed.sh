#!/usr/bin/env bash
set -eu -o pipefail
# Usage: bash run_fixed.sh RUST_BIN BASE_INPUTS_DIRECTORY PAIR_OUTPUT_DIRECTORY
bin=$(realpath "$1"); s=$(realpath "$2"); mkdir -p "$3"; out=$(realpath "$3")
for a in base alt;do
  if test "$a" = base;then p="$s/source/";else p="$s/alt.";fi
  man="${p}manifest.json";mm="${p}mm.json"
  spec="kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;cfl=dyadic;mm=$mm"
  prefix="$out/$a"
  test ! -e "$prefix.json";test ! -e "$prefix.requests.json";test ! -e "$prefix.rides.json"
  sha256sum "$bin" "$man" "$mm" >"$prefix.sources"
  METROFLOW_QIM_TRIP_CAUSES="$prefix.requests.json" METROFLOW_QIM_RIDES="$prefix.rides.json" nice -n 15 "$bin" --threads=1 "$man" 86400 "$prefix.json" "$(seq -s, 300 300 86400)" "$spec" >"$prefix.stdout" 2>"$prefix.stderr"
  sha256sum "$prefix.json" "$prefix.requests.json" "$prefix.rides.json" >"$prefix.hashes"
  echo "$a complete"
done
