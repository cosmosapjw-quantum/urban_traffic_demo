#!/usr/bin/env python3
"""Display native control-adjusted LUTI block contrasts, in the historical tabular format.

Run with LUTI_DIR CAMPAIGN.... Set METROFLOW_NATIVE_BIN_DIR to the release
directory or make metroflow-qim-feedback-control available on PATH.
The reported SE is the descriptive iid-block formula only.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys


def display(value, digits, scale=1):
    return "NA" if value is None else round(value * scale, digits)


def legacy_group(group, field):
    # Empty groups historically printed 0.0, alongside the explicit zero count.
    if group["raw"]["n"] == 0:
        return 0.0
    return display(group[field]["mean"], 2, 1000)


def main(args):
    if len(args) < 2:
        print("usage: feedback_control.py LUTI_DIR CAMPAIGN...", file=sys.stderr)
        return 2
    name = "metroflow-qim-feedback-control"
    directory = os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    binary = str(Path(directory).expanduser() / name) if directory else shutil.which(name)
    if not binary:
        print(f"{name} unavailable. Set METROFLOW_NATIVE_BIN_DIR.", file=sys.stderr)
        return 127
    workers = os.environ.get("METROFLOW_FEEDBACK_WORKERS", "1")
    try:
        proc = subprocess.run([binary, "scan", args[0], workers, *args[1:]],
                              stdout=subprocess.PIPE, check=False)
    except OSError as exc:
        print(str(exc), file=sys.stderr)
        return 126
    if proc.returncode:
        return proc.returncode
    report = json.loads(proc.stdout)
    for campaign in report["campaigns"]:
        for row in campaign["transitions"]:
            project, fill = row["project"], row["fill"]
            print(campaign["name"], row["epoch"], "slope", display(row["slope"], 3),
                  "ctrl", row["controls"], "proj", project["raw"]["n"],
                  "mean resid x1e3", legacy_group(project, "residual"),
                  "fill", fill["raw"]["n"], legacy_group(fill, "residual"),
                  "raw proj d x1e3", legacy_group(project, "raw"))
    for label, key in (("proj", "pooled_project"), ("fill", "pooled_fill")):
        group = report[key]
        print("ALL", label, group["n"], "mean residual x1e3",
              display(group["mean"], 3, 1000), "se x1e3",
              display(group["se_if_iid"], 3, 1000))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
