"""Verify shared-access campaign receipts through Rust (strict source hashes)."""
import argparse
import os
import shutil
import subprocess
from pathlib import Path

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory",type=Path)
    p.add_argument("--out",type=Path,required=True)
    a=p.parse_args()
    native=os.environ.get("METROFLOW_QIM_TRIP_REPORT") or shutil.which("metroflow-qim-trip-report")
    if not native:
        raise SystemExit("metroflow-qim-trip-report required")
    subprocess.run([native,"access-summary",a.directory,a.out],check=True)

if __name__=="__main__":
    main()
