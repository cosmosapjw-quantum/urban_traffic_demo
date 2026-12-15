"""Compare frozen predictions through the native backend."""
import argparse
import os
import shutil
import subprocess
from pathlib import Path

p=argparse.ArgumentParser(description=__doc__)
p.add_argument("prediction",type=Path)
p.add_argument("output",type=Path)
p.add_argument("native_jsonl",type=Path,nargs="+")
args=p.parse_args()
native=os.environ.get("METROFLOW_QIM_TRIP_REPORT") or shutil.which("metroflow-qim-trip-report")
if not native:
    raise SystemExit("metroflow-qim-trip-report required")
subprocess.run([native,"forward-score",args.prediction,args.output,*args.native_jsonl],check=True)
