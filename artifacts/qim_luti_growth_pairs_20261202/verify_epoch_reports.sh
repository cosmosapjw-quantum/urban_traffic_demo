#!/usr/bin/env bash
# Compare original independent reports with current Rust-backed frontends.
# Run at repository root after cargo build --release --bin metroflow-qim-luti-report.
set -euo pipefail
archive=${1:?usage: verify_epoch_reports.sh ARCHIVE FRESH NEW_RESULTS}
fresh=${2:?fresh 6-arm root required}
out=${3:?new result directory required}
mkdir "$out"
out=$(realpath "$out")
export PYTHONDONTWRITEBYTECODE=1
export METROFLOW_NATIVE_BIN_DIR=${METROFLOW_NATIVE_BIN_DIR:-"$PWD/target/release"}
s=artifacts/qim_luti_feedback_20261202/scripts
mapfile -t names < <(for p in "$archive"/*/state_0.json; do basename "$(dirname "$p")"; done | LC_ALL=C sort)
git show "4c3e3b6f:$s/cost_report.py" > "$out/old-cost.py"
git show "4c3e3b6f:$s/luti_analyze.py" > "$out/old-epochs.py"
python3 "$out/old-cost.py" "$archive" "$out/old-cost.json" > "$out/old-cost.txt"
python3 "$s/cost_report.py" "$archive" "$out/new-cost.json" > "$out/new-cost.txt"
python3 "$out/old-epochs.py" "$archive" "$out/old-epochs.json" "${names[@]}" > "$out/old-epochs.txt"
python3 "$s/luti_analyze.py" "$archive" "$out/new-epochs.json" "${names[@]}" > "$out/new-epochs.txt"
for kind in cost epochs; do
    cmp "$out/old-$kind.txt" "$out/new-$kind.txt"
    python3 - "$out/old-$kind.json" "$out/new-$kind.json" <<'PY'
import json, sys
with open(sys.argv[1]) as left, open(sys.argv[2]) as right:
    assert json.load(left) == json.load(right)
PY
done
arms=(b_valley c3_valley b_river c3_river b_coastal c3_coastal)
python3 "$s/cost_report.py" "$fresh" "$out/fresh-cost.json" > "$out/fresh-cost.txt"
python3 "$s/luti_analyze.py" "$fresh" "$out/fresh-epochs.json" "${arms[@]}" > "$out/fresh-epochs.txt"
python3 - "$out/fresh-cost.json" "$out/fresh-epochs.json" "${arms[@]}" <<'PY'
import json, sys
with open(sys.argv[1]) as f: costs=json.load(f)
with open(sys.argv[2]) as f: epochs=json.load(f)["campaigns"]
for arm in sys.argv[3:]:
    assert costs[arm]["days"] == 6 and len(costs[arm]["step_wall_s"]) == 5
    assert epochs[arm]["complete"] and len(epochs[arm]["epochs"]) == 6
PY
