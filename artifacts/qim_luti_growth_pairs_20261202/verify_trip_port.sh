#!/usr/bin/env bash
# Run from any directory. Arguments are the archived raw root and a new output directory.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
raw=$(realpath "${1:?archive directory}")
out=$(realpath -m "${2:?output directory}")
mkdir -p "$out"
export METROFLOW_NATIVE_BIN_DIR=${METROFLOW_NATIVE_BIN_DIR:-"$repo/target/release"}
export RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-4}
base=4c3e3b6fc38ac263d0475589626a2b1a762da3b1
for lane in l1 l3; do
    frontend=artifacts/qim_luti_feedback_20261202/scripts/${lane}_analyze.py
    git -C "$repo" show "$base:$frontend" > "$out/${lane}_oracle.py"
    /usr/bin/time -f '%e %U %S %M' -o "$out/$lane.python.time" python3 "$out/${lane}_oracle.py" "$raw/$lane" "$out/$lane.python.json" > "$out/$lane.python.txt"
    /usr/bin/time -f '%e %U %S %M' -o "$out/$lane.rust.time" python3 "$repo/$frontend" "$raw/$lane" "$out/$lane.rust.json" > "$out/$lane.rust.txt"
    cmp "$out/$lane.python.txt" "$out/$lane.rust.txt"
    python3 - "$out/$lane.python.json" "$out/$lane.rust.json" <<'PY'
import json, sys
with open(sys.argv[1]) as old, open(sys.argv[2]) as new:
    if json.load(old) != json.load(new):
        raise SystemExit("numeric or structural mismatch")
PY
done
# A missing hour cannot be interpreted as zero completed flow.
python3 - "$raw/l1" "$METROFLOW_NATIVE_BIN_DIR/metroflow-qim-trip-report" <<'PY'
import copy, json, pathlib, subprocess, sys, tempfile
source, binary = map(pathlib.Path, sys.argv[1:])
with tempfile.TemporaryDirectory() as tmp:
    root = pathlib.Path(tmp)
    for step in ("10", "5", "2.5"):
        name = f"car_birth_dt{step}"
        for ext in (".json", ".time"):
            (root / (name + ext)).write_bytes((source / (name + ext)).read_bytes())
    file = root / "car_birth_dt10.json"
    day = json.loads(file.read_text())
    for case in ("empty", "truncated", "unordered", "different horizon"):
        changed = copy.deepcopy(day)
        grid = changed["hourly"]
        if case == "empty":
            grid.clear()
        elif case == "unordered":
            grid[0], grid[1] = grid[1], grid[0]
        else:
            grid.pop()
            if case == "different horizon":
                changed["time_s"] -= 3600
        file.write_text(json.dumps(changed))
        proc = subprocess.run([binary, "l1", root, root / "unused"], capture_output=True)
        if not proc.returncode or not any(x in proc.stderr for x in (b"hourly grid", b"unordered hour", b"mismatched T04 horizons")):
            raise SystemExit(f"{case}: unexpected result {proc.returncode}: {proc.stderr!r}")
PY
