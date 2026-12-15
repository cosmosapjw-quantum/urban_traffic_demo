#!/usr/bin/env bash
# Compare the original Python oracle with the current thin frontends and native binary.
set -euo pipefail
root=$(git rev-parse --show-toplevel)
cd "$root"
d=$(realpath "${1:?LUTI raw directory}")
o=$(realpath -m "${2:?new output directory}")
export METROFLOW_NATIVE_BIN_DIR=$(realpath "${3:?directory containing native transit-plan binary}")
mkdir "$o"
s=artifacts/qim_luti_feedback_20261202/scripts
git show 4c3e3b6f:"$s/transit_tables.py" > "$o/old-transit.py"
git show 4c3e3b6f:"$s/adapter_compare.py" > "$o/old-adapter.py"
shopt -s nullglob
paths=("$d"/l2/{valley,river,coastal}/{arterial-base,arterial-high,prior_load,prior_denied,prior_marginal,prior_delay}.json "$d"/l4m2/CL*.json)
access=("$d"/luti/pC3_ah/access_{0..5}.json)
python3 "$o/old-transit.py" "$o/old-transit.json" "${paths[@]}" > "$o/old-transit.txt"
python3 "$s/transit_tables.py" "$o/new-transit.json" "${paths[@]}" > "$o/new-transit.txt"
python3 "$o/old-adapter.py" "${access[@]}" > "$o/old-adapter.txt"
python3 "$s/adapter_compare.py" "${access[@]}" > "$o/new-adapter.txt"
python3 - "$o" <<'CHECK'
import json
from pathlib import Path
import sys

def read_stream(path):
    text = path.read_text().strip()
    rows = []
    while text:
        row, end = json.JSONDecoder().raw_decode(text)
        rows.append(row)
        text = text[end:].strip()
    return rows

root = Path(sys.argv[1])
for metric, count in (("transit", 26), ("adapter", 6)):
    if metric == "transit":
        old, new = [json.loads((root / f"{s}-transit.json").read_bytes()) for s in ("old", "new")]
    else:
        old, new = [read_stream(root / f"{s}-adapter.txt") for s in ("old", "new")]
    if old != new or len(old) != count:
        raise ValueError(f"{metric}: differing records or count")
    print(f"{metric}: {count} records, all JSON fields equal")
CHECK
