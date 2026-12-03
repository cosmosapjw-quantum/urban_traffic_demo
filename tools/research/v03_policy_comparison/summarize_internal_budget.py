"""Summarize historical conditional-budget diagnostics using Rust."""
import argparse
import os
import shutil
import subprocess
from pathlib import Path

def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("control", "control-monitor", "wide", "wide-monitor", "output"):
        p.add_argument("--"+name, type=Path, required=True)
    a=p.parse_args()
    native=os.environ.get("METROFLOW_QIM_TRIP_REPORT") or shutil.which("metroflow-qim-trip-report")
    if not native:
        raise SystemExit("metroflow-qim-trip-report required")
    subprocess.run([native,"budget-summary",a.control,a.control_monitor,a.wide,a.wide_monitor,a.output],check=True)

if __name__ == "__main__":
    main()
