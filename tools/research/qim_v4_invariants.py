#!/usr/bin/env python3
"""Launch the native QIM crossing-trace audit; no scientific Python fallback.

The frozen independent CPython3.12.3 reference is
 tools/research/oracles/qim_v4_invariants_python312.py.
Usage: qim_v4_invariants.py CASES.json [OUTPUT.json] [--threads N] [--reference]
"""
import argparse
import os
import shutil


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cases")
    parser.add_argument("output", nargs="?")
    parser.add_argument("--threads", type=int, default=1)
    parser.add_argument("--reference", action="store_true")
    args = parser.parse_args()
    if args.threads < 1:
        parser.error("--threads must be positive")
    native = os.environ.get("METROFLOW_QIM_TRIP_REPORT") or shutil.which("metroflow-qim-trip-report")
    if not native:
        parser.exit(2, "metroflow-qim-trip-report required; set METROFLOW_QIM_TRIP_REPORT\n")
    command = [native, "invariants", args.cases]
    if args.output is not None:
        command.append(args.output)
    command.extend(["--threads", str(args.threads)])
    if args.reference:
        command.append("--reference")
    try:
        os.execvp(native, command)
    except OSError as error:
        parser.exit(2, f"cannot launch metroflow-qim-trip-report: {error}\n")


if __name__ == "__main__":
    main()
