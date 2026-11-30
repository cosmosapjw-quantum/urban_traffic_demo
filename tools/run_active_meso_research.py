#!/usr/bin/env python3
"""Compatibility frontend: the historical two-speed research runs in Rust."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys

def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output-dir", type=Path, required=True)
    p.add_argument("--map", type=Path)
    p.add_argument("--bin-dir", type=Path)
    p.add_argument("--kernel", choices=("baseline","cached","avx2","parallel","parallel-avx2"), default="cached")
    p.add_argument("--threads", type=int, default=1)
    a = p.parse_args(argv)
    directory = a.bin_dir or os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    exe = str((Path(directory)/"metroflow-two-speed").resolve()) if directory else shutil.which("metroflow-two-speed")
    if not exe or not Path(exe).is_file():
        print("Rust backend metroflow-two-speed unavailable; no Python fallback.", file=sys.stderr)
        return 127
    args = [exe,"suite",str(a.output_dir),a.kernel,str(a.threads)]
    if a.map:
        args.append(str(a.map))
    try:
        return subprocess.run(args,check=False).returncode
    except OSError as exc:
        print(str(exc),file=sys.stderr)
        return 126

if __name__ == "__main__":
    raise SystemExit(main())
