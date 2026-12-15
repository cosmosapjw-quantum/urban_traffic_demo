#!/usr/bin/env python3
"""L1 analysis (independent of the engine audit): offer/entry order from the trip tables, T04 time-grid
comparison of the birth and offer admission laws. usage: l1_analyze.py L1_DIR OUT_JSON"""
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
subprocess.run([binary, "l1", *sys.argv[1:]], check=True)
with open(sys.argv[2]) as source:
    res = json.load(source)
for k, v in res['t04'].items():
    for p in ('10_vs_5', '5_vs_2.5'):
        row = v[p]
        print(k, p, {m: (round(row[m]['dt'], 2), round(row[m]['ref'], 2), round(row[m]['err'], 2), row[m]['pass']) for m in ['out_mean', 'road_mean']},
              round(row['completion_curve']['err_share'], 4), row['completion_curve']['pass'])
for n, t in res['trip_tables'].items():
    keys = ("car_rows", "with_entry", "entered_before_offer", "max_lead_s", "release_after_offer")
    print(n, {k: t[k] for k in keys})
