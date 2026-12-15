#!/usr/bin/env python3
"""L3: source waits (entry - offer) by vehicle mode and origin cell, node-first vs weighted (reporting).
usage: l3_analyze.py L3_DIR OUT_JSON"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

if len(sys.argv) != 3:
    sys.exit("expected INPUT_DIRECTORY OUTPUT_JSON")
name = "metroflow-qim-trip-report"
directory = os.environ.get("METROFLOW_NATIVE_BIN_DIR")
binary = str(Path(directory).expanduser() / name) if directory else shutil.which(name)
if not binary:
    sys.exit(f"{name} unavailable. Set METROFLOW_NATIVE_BIN_DIR.")
subprocess.run([binary, "l3", *sys.argv[1:]], check=True)
with open(sys.argv[2]) as source:
    res = json.load(source)
for k, v in res.items():
    print(k, {m: (v[m]['n'], round(v[m]['mean_s'], 1), round(v[m]['p95_s'], 1), round(v[m]['max_s'], 1), v[m]['over_600_s']) for m in ('car', 'freight', 'bus_leg') if m in v},
          v['car_origin_cells']['cells_mean_over_60_s'], v['outcomes']['transit_completed'], round(v['outcomes']['transit_d2d_mean_s'] or 0, 1),
          round(v['outcomes']['car_outward_mean_s'], 1), v['wall'])
