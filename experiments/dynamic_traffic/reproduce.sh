#!/usr/bin/env bash
# Use a new scratch directory. Never overwrite any published evidence.
set -euo pipefail
e=$(cd "$(dirname "$0")" && pwd -P)
root=$(cd "$e/../.." && pwd -P)
mode=${1:-evidence}
case "$mode" in evidence|rerun) ;; *) echo "usage: bash reproduce.sh [evidence|rerun] [metroflow-qim-run]"; exit 2;;esac
t=$(mktemp -d "${TMPDIR:-/tmp}/metroflow-compare.XXXXXXXX")
echo "working directory: $t"
mkdir -p "$t/analysis"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$t/target}"
cargo build --release --locked --bins --manifest-path "$e/Cargo.toml"
tool="$CARGO_TARGET_DIR/release/weeks"
if [[ "$mode" = evidence ]];then
  (cd "$t";tar -xJf "$e/results/runs.tar.xz";sha256sum -c "$e/results/run_files.sha256")
  (cd "$t";tar -xJf "$e/results/speed.tar.xz";sha256sum -c "$e/results/speed.sha256")
else
  runner=${2:-}
  if [[ -z $runner ]]; then
    cargo build --release --locked -p metroflow-rust --bin metroflow-qim-run --manifest-path "$root/Cargo.toml" --target-dir "$t/engine"
    runner="$t/engine/release/metroflow-qim-run"
  fi
  runner=$(realpath "$runner")
  sha256sum "$runner"
fi
runarm(){
local k=$1 arm=$2 dir=$3 pre=$4
mkdir -p "$dir"; test ! -e "$dir/run.json" || return 1
local spec="kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;cfl=dyadic;routing=dynamic;route_update=60;route_rel=0;route_abs=${5:-5};route_max=2;route_gap=300;adaptive=finite;enroute=on;mm=${pre}mm.json"
export METROFLOW_QIM_DEST_OBSERVE=1 METROFLOW_QIM_ACCESS_OUT="$dir/access.json"
echo "START $k $arm $(date -Is)"
nice -n 13 "$runner" --threads=1 "${pre}manifest.json" 86400 "$dir/run.json" "$(seq -s, 300 300 86400)" "$spec" >"$dir/run.out" 2>"$dir/log" || { tail -c 520 "$dir/log";return 2; }
echo "DONE $k $arm $(date -Is)"
}
for k in river_weekday_s17 coastal_weekend_s41 valley_weekday_s7;do
  wd="$t/primary/$k"
  out="$t/analysis/$k"
  q=15001; if [[ "$k" = coastal* ]];then q=39999;fi
  if [[ $mode = rerun ]];then
    runarm "$k" A0 "$wd/A0" "$e/$k/source/"
    runarm "$k" B0 "$wd/B0" "$e/$k/alt."
  fi
  for i in {0..121};do
    "$tool" "$e/$k" "$wd" "$out" 7200
    sub=$(cat "$out/next"); if [[ -z "$sub" ]];then break;fi
    [[ $mode = rerun && "$sub" =~ ^B[0-9]+$ ]]
    runarm "$k" "$sub" "$wd/$sub" "$wd/$sub/"
  done
  test ! -s "$out/next"
  gzip -nfc "$out/dynamic.json" > "$out/dynamic.json.gz"
  # Regenerate the identical one-person perturbation inputs before reading the run.
  if [[ $mode = evidence ]];then
    mv "$wd/B$q/run.json" "$t/probe.json"
  fi
  "$tool" "$e/$k" "$wd" "$out" probe "$q"
  if [[ $mode = evidence ]];then
    mv "$t/probe.json" "$wd/B$q/run.json"
  else
    runarm "$k" "B$q" "$wd/B$q" "$wd/B$q/"
  fi
  "$tool" "$e/$k" "$wd" "$out" probe "$q"
  if [[ $mode = evidence ]];then
    # A new execution may have different wall times and run hashes.
    gzip -cd "$e/$k/dynamic.json.gz" | cmp - "$out/dynamic.json"
    cmp "$out/probe_$q.json" "$e/$k/probe_$q.json"
  fi
  cmp "$out/weekly.csv" "$e/$k/weekly.csv"
  cmp "$out/certificate.json" "$e/$k/certificate.json"
  for r in A0 B0 "B$q";do cmp "$wd/$r/rows.csv" "$e/results/primary/$k/$r/rows.csv";done
done
if [[ $mode = rerun ]];then
  k=river_weekday_s17
  control(){
    runarm "$k" A "$t/$1/A" "$e/$k/source/" 864000
    runarm "$k" B "$t/$1/B" "$e/$k/alt." 864000
  }
  control placebos
  mkdir "$t/speed"
  cp -r "$root"/{crates,Cargo.lock,Cargo.toml} "$t/speed"
  (cd "$t/speed"; patch -p1 < "$e/results/speed.patch";cargo build --release --locked -p metroflow-rust --bin metroflow-qim-run --target-dir "$t/speed-target")
  runner="$t/speed-target/release/metroflow-qim-run"
  control slower
fi
"$CARGO_TARGET_DIR/release/compare" "$e" "$t" "$t/analysis"
cmp "$e/results/effects.csv" "$t/analysis/effects.csv"
echo "Reproduced daily counts, weekly trajectories, convergence and transit contrasts."