#!/usr/bin/env bash
# Re-run the fixed review pair with the shipped Linux x86_64 executables.
# Python below performs file integrity checks/orchestration only; Rust owns all physics.
set -euo pipefail
if [ "$#" -ne 2 ]; then
  echo "usage: bash reproduce.sh PATH_TO_SOURCE_REPO NEW_OUTPUT_DIR" >&2
  exit 2
fi
PACKAGE_DIR="$(cd -- "$(dirname -- "$0")" && pwd)"
SOURCE_REPO="$(cd -- "$1" && pwd)"
case "$2" in /*) OUTPUT_DIR="$2";; *) OUTPUT_DIR="$PWD/$2";; esac
test ! -e "$OUTPUT_DIR" || { echo "output directory must be new" >&2; exit 2; }
test "$(uname -s)" = Linux && test "$(uname -m)" = x86_64 || {
  echo "Bundled executables require Linux x86_64. Build the pinned source on your platform." >&2; exit 2;
}
python3 - "$PACKAGE_DIR" "$SOURCE_REPO" <<'PY'
import hashlib,json,pathlib,subprocess,sys
p=pathlib.Path(sys.argv[1]);m=json.loads((p/'manifest.json').read_text())
for rel,entry in m['files'].items():
    b=(p/rel).read_bytes()
    assert len(b)==entry['bytes'] and hashlib.sha256(b).hexdigest()==entry['sha256'],rel
head=subprocess.check_output(['git','-C',sys.argv[2],'rev-parse','HEAD'],text=True).strip()
assert head==m['source']['commit_sha'],'Use a clean checkout of manifest source.commit_sha'
subprocess.run(['git','-C',sys.argv[2],'diff','--quiet','HEAD','--','crates','frontend','tools'],check=True)
print('Package hashes and source version verified.')
PY
mkdir -p "$OUTPUT_DIR"
chmod u+x "$PACKAGE_DIR/bin/metroflow-qim-run" "$PACKAGE_DIR/bin/metroflow"
NATIVE="$PACKAGE_DIR/bin/metroflow-qim-run"
CONTROL="$PACKAGE_DIR/bin/metroflow"
sha_file() { sha256sum "$1" | cut -d ' ' -f 1; }
ulimit -v 8388608
for arm in baseline detour; do
  run_dir="$OUTPUT_DIR/$arm"
  mkdir -p "$run_dir"
  manifest="$PACKAGE_DIR/inputs/$arm/manifest.json"
  mm="$PACKAGE_DIR/inputs/$arm/mm.json"
  spec="kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off;mm=$mm"
  /usr/bin/time -v -o "$run_dir/time.txt" timeout 7200 env -i \
    PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 \
    METROFLOW_QIM_ACCESS_OUT="$run_dir/access_0.json" \
    METROFLOW_QIM_CHOICE_OBSERVE=1 METROFLOW_QIM_DEST_OBSERVE=1 \
    METROFLOW_QIM_TRIP_TABLE="$run_dir/trips.csv" METROFLOW_QIM_TRIP_CELLS=1586 \
    "$NATIVE" --stream "$manifest" 86400 "$run_dir/day.json" 300 27000,28800 "$spec" \
    > "$run_dir/stream.jsonl" 2> "$run_dir/stderr.log"
  "$CONTROL" qim-review "$PACKAGE_DIR/inputs/base_city.json" "$(sha_file "$PACKAGE_DIR/inputs/base_city.json")" \
    "$manifest" "$(sha_file "$manifest")" "$run_dir/day.json" "$(sha_file "$run_dir/day.json")" \
    "$run_dir/stream.jsonl" "$(sha_file "$run_dir/stream.jsonl")" "$run_dir/projection" "$arm" \
    > "$run_dir/projection_result.json"
done
"$CONTROL" qim-review-compare "$OUTPUT_DIR/baseline/projection" "$OUTPUT_DIR/detour/projection" \
  "$PACKAGE_DIR/inputs/baseline/mm.json" "$PACKAGE_DIR/inputs/detour/mm.json" "$OUTPUT_DIR/comparison.json"
python3 - "$PACKAGE_DIR" "$OUTPUT_DIR" <<'PY'
import hashlib,json,pathlib,sys
p,o=map(pathlib.Path,sys.argv[1:])
for arm in ['baseline','detour']:
    reference=json.loads((p/'data'/arm/'day.json').read_text())
    actual=json.loads((o/arm/'day.json').read_text())
    for key in ['persons','vehicles','road_totals','road_ledger_by_class','car_travel_time_s',
                'route_choice','route_probes','series_per_minute','qim_choice_by_purpose_hour',
                'qim_choice_by_purpose_od','state_digests']:
        assert actual[key]==reference[key],(arm,key)
    digest=lambda f:hashlib.sha256(f.read_bytes()).hexdigest()
    assert digest(o/arm/'trips.csv')==digest(p/'data'/arm/'trips.csv'),arm
print('Both full-day canonical states, scientific fields and trip CSV bytes match the shipped reference.')
PY
PYTHONPATH="$SOURCE_REPO/frontend/src" python3 -m metroflow_frontend \
  "$OUTPUT_DIR/baseline/projection/spatial.json" --html --compare "$OUTPUT_DIR/detour/projection/spatial.json" \
  > "$OUTPUT_DIR/review.html"
echo "Native reproduction and HTML export completed: $OUTPUT_DIR"
