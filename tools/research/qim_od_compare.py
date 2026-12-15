#!/usr/bin/env python3
"""Display the native completed-trip OD contrast."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

E, X, Y, OUT = sys.argv[1:5]
bindir = os.getenv("METROFLOW_NATIVE_BIN_DIR")
binary = str(Path(bindir) / "metroflow-qim-trip-report") if bindir else shutil.which("metroflow-qim-trip-report")
if not binary:
    raise SystemExit("metroflow-qim-trip-report unavailable; set METROFLOW_NATIVE_BIN_DIR")
subprocess.run([binary, "od", E, X, Y, OUT], check=True)
with open(OUT, encoding="utf-8") as stream:
    res = json.load(stream)
for k in ("all", "affected", "unaffected"):
    v = res[k]
    v = {key: v[key] for key in ("ods", "worse", "better", "equal", "trips_in_worse_ods", "trips_in_better_ods",
        "trip_weighted_change_s", "worse_mean_increase_s", "worse_p95_increase_s", "worst")}
    print(k, {a: (round(b, 2) if isinstance(b, float) else b) for a, b in v.items() if a != 'worst'})
    print('   worst', [(w['od'], w['n'], round(w['change_s'], 1)) for w in v['worst'][:5]])
