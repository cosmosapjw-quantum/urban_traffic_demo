#!/usr/bin/env python3
"""Display a native LUTI policy comparison: LUTI_DIR OUT.json REF [CAMPAIGN ...]."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys


def main():
    root = Path(__file__).resolve().parents[3]
    binary = os.environ.get("METROFLOW_QIM_POLICY_BIN") or shutil.which("metroflow-qim-policy-compare")
    binary = binary or root / "target/release/metroflow-qim-policy-compare"
    directory, output, reference, *names = sys.argv[1:]
    report = json.loads(subprocess.check_output([binary, directory, reference, *names]))
    Path(output).write_text(json.dumps(report, indent=1), encoding="utf-8")
    for name in [reference, *names]:
        for epoch in report["epochs"][name]:
            print(name, epoch["epoch"], epoch["population"], epoch["requested"],
                  epoch["requested_per_resident"], epoch["completed"], epoch["unreachable"],
                  epoch["unfinished"], epoch["city_impedance"], epoch.get("inmigrant_impedance"),
                  epoch.get("feedback_impedance_change"), ",".join(epoch.get("project_blocks", [])))
    for name, result in report["vs_reference"].items():
        print("vs", reference, name, result)


if __name__ == "__main__":
    main()
