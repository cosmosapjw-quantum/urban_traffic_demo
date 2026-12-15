#!/usr/bin/env python3
"""Launch native G5 independent-reference diagnostics.

Scientific calculations live in metroflow-qim-trip-report. The archived Python
oracle remains a separate parity reference; this frontend has no fallback.
"""
import argparse
import os
import shutil


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cases", metavar="G5_CASES_JSON")
    parser.add_argument("report", metavar="REPORT_JSON", nargs="?")
    args = parser.parse_args()
    native = os.environ.get("METROFLOW_QIM_TRIP_REPORT") or shutil.which("metroflow-qim-trip-report")
    if not native:
        parser.exit(2, "metroflow-qim-trip-report required; set METROFLOW_QIM_TRIP_REPORT\n")
    command = [native, "g5-reference", args.cases]
    if args.report is not None:
        command.append(args.report)
    try:
        os.execvp(native, command)
    except OSError as error:
        parser.exit(2, f"cannot launch metroflow-qim-trip-report: {error}\n")


if __name__ == "__main__":
    main()
