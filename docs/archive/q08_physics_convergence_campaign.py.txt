"""Launch the native four-grid refinement on the PLAN cases and the fabric flagship."""

import argparse
import json
import subprocess
from pathlib import Path


def run(directory, label, *args):
    command = ["timeout", "--kill-after=5s", "7200", "prlimit", "--as=8589934592", "--", *args]
    with (directory / f"{label}.stdout").open("xb") as out, (directory / f"{label}.stderr").open("xb") as err:
        subprocess.run(command, stdout=out, stderr=err, check=True)


def campaign(bins, raw, output):
    plan = json.loads(Path("docs/qim/PLAN.json").read_bytes())
    output.mkdir(parents=True, exist_ok=False)
    failures = []
    for case in [*plan["cases"], "fabric_compact_river_s11"]:
        for dt in ("10", "5", "2.5", "1.25"):
            cell = output / case / dt
            cell.mkdir(parents=True)
            man = cell / "manifest.json"
            mm = cell / "mm.json"
            matrix = plan["matrix"]
            label = case
            extra = []
            try:
                if case == "fabric_compact_river_s11":
                    matrix = "scenarios/morph/matrix.json"
                    label = "morph_weekday_a"
                    city = raw / "sim" / case / "city.json"
                    run(cell, "prepare", bins / "metroflow-native-city", "prepare", matrix, label, "1", dt, cell / "prepared", city)
                    man = cell / "prepared/manifest.json"
                    extra = ["bridge_urban", f"snapshot={city}"]
                else:
                    run(cell, "prepare", bins / "metroflow-frozen-prepare", ".", matrix, label, "1", dt, man, cell / "prepare.json")
                run(cell, "sidecar", bins / "metroflow-qim-mm-prepare", ".", matrix, label, man, plan["service"], mm, *extra)
            except subprocess.CalledProcessError as error:
                failures.append([case, dt, "prepare", error.returncode])
                continue
            horizons = {plan["refinement"]["case_horizon_overrides"].get(case, {}).get("horizon_s", plan["refinement"]["horizon_s"])}
            if dt == "5" or case == "coastal_weekend_s41":
                horizons.add(86400)
            for end in sorted(horizons):
                try:
                    run(cell, str(end), bins / "metroflow-qim-run", "--threads=1", man, str(end), cell / f"{end}.json", str(end),
                        f"{plan['candidate_spec']};mm={mm}")
                except subprocess.CalledProcessError as error:
                    failures.append([case, dt, end, error.returncode])
    (output / "failures.json").write_text(json.dumps(failures, indent=2) + "\n")
    if failures:
        raise SystemExit(f"native runs failed: {failures}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("bins", "raw", "out"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    options = parser.parse_args()
    campaign(options.bins, options.raw, options.out)
