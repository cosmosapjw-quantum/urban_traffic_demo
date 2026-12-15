#!/usr/bin/env python3
"""Independent structural/numerical parity check; no production calculation."""
import hashlib
import json
import math
import statistics
from decimal import Decimal
from pathlib import Path

ROOT = Path("/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/g5_port")
contract = json.loads((ROOT / "parity_contract.json").read_text())
EPS = contract["epsilon"]
reference = json.loads((ROOT / "oracle_report.json").read_text())

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def compare(ref, got):
    stats = {"float_count": 0, "integer_count": 0, "boolean_count": 0,
             "null_count": 0, "string_count": 0, "array_count": 0,
             "object_count": 0, "max_abs_diff": 0.0, "max_relative_diff": 0.0,
             "max_scaled_abs_diff": 0.0, "zero_reference_nonzero_count": 0}
    failures = []
    def walk(a, b, path="$"):
        if isinstance(a, dict):
            stats["object_count"] += 1
            if not isinstance(b, dict) or set(a) != set(b):
                failures.append({"path": path, "kind": "object_keys"})
                return
            for key in a:
                walk(a[key], b[key], path + "/" + key)
        elif isinstance(a, list):
            stats["array_count"] += 1
            if not isinstance(b, list) or len(a) != len(b):
                failures.append({"path": path, "kind": "array_shape"})
                return
            for i, (x, y) in enumerate(zip(a, b)):
                walk(x, y, path + "/" + str(i))
        elif isinstance(a, bool):
            stats["boolean_count"] += 1
            if type(b) is not bool or a != b:
                failures.append({"path": path, "kind": "boolean", "reference": a, "native": b})
        elif a is None:
            stats["null_count"] += 1
            if b is not None:
                failures.append({"path": path, "kind": "null"})
        elif isinstance(a, int):
            stats["integer_count"] += 1
            if type(b) is not int or a != b:
                failures.append({"path": path, "kind": "count", "reference": a, "native": b})
        elif isinstance(a, float):
            stats["float_count"] += 1
            if type(b) not in (float, int) or not math.isfinite(a) or not math.isfinite(b):
                failures.append({"path": path, "kind": "finite_number"})
                return
            delta = abs(b-a)
            relative = delta / abs(a) if a else (0.0 if delta == 0.0 else None)
            scaled = delta / max(1.0, abs(a))
            if delta > stats["max_abs_diff"]:
                stats["max_abs_diff"], stats["max_abs_path"] = delta, path
            if relative is not None and relative > stats["max_relative_diff"]:
                stats["max_relative_diff"], stats["max_relative_path"] = relative, path
            if a == 0.0 and delta != 0.0:
                stats["zero_reference_nonzero_count"] += 1
            stats["max_scaled_abs_diff"] = max(stats["max_scaled_abs_diff"], scaled)
            bound = 64 * EPS * max(1.0, abs(a))
            if delta > bound:
                failures.append({"path": path, "kind": "numeric_bound", "reference": a,
                                 "native": b, "absolute_difference": delta, "bound": bound})
        else:
            stats["string_count"] += 1
            if type(a) is not type(b) or a != b:
                failures.append({"path": path, "kind": "string"})
    walk(ref, got)
    return {"pass": not failures, **stats, "failures": failures}

rows = []
for repeat in (1, 2, 3):
    for arm in ("python", "native1", "native4"):
        stem = ROOT / f"bench_{repeat}_{arm}"
        report_path = stem.with_suffix(".json")
        output = json.loads(report_path.read_text())
        result = compare(reference, output)
        exit_code = int(stem.with_suffix(".exit").read_text())
        stdout = json.loads(stem.with_suffix(".stdout").read_text())
        clocks = dict(line.split("=", 1) for line in stem.with_suffix(".clock").read_text().splitlines())
        elapsed = float(Decimal(clocks["end_epoch_s"])-Decimal(clocks["start_epoch_s"]))
        time = {k: float(v) if k.endswith("_s") else int(v) for k, v in
                (word.split("=", 1) for word in stem.with_suffix(".time").read_text().split())}
        result["pass"] &= (exit_code == 1 and stdout == contract["expected_results"]
                          and output["results"] == contract["expected_results"]
                          and stem.with_suffix(".stderr").read_bytes() == b"")
        rows.append({"repeat": repeat, "arm": arm, "report_sha256": sha(report_path),
                     "exit_code": exit_code, "elapsed_wall_s": elapsed, **time, "parity": result})

native_hashes = sorted(set(row["report_sha256"] for row in rows if row["arm"].startswith("native")))
summaries = {}
for arm in ("python", "native1", "native4"):
    selected = [r for r in rows if r["arm"] == arm]
    elapsed = [r["elapsed_wall_s"] for r in selected]
    summaries[arm] = {
        "wall_samples_s": elapsed, "median_wall_s": statistics.median(elapsed),
        "min_wall_s": min(elapsed), "max_wall_s": max(elapsed),
        "gnu_time_wall_samples_s": [r["wall_s"] for r in selected],
        "peak_rss_samples_kib": [r["peak_rss_kib"] for r in selected],
        "median_peak_rss_kib": statistics.median(r["peak_rss_kib"] for r in selected),
    }
summaries["speed_ratios_from_median_wall"] = {
    "python_over_native1": summaries["python"]["median_wall_s"] / summaries["native1"]["median_wall_s"],
    "python_over_native4": summaries["python"]["median_wall_s"] / summaries["native4"]["median_wall_s"],
    "native1_over_native4": summaries["native1"]["median_wall_s"] / summaries["native4"]["median_wall_s"],
}
receipt = {
    "schema": "metroflow.g5_port.parity_result.v1",
    "contract": "parity_contract.json",
    "pass": all(row["parity"]["pass"] for row in rows) and len(native_hashes) == 1,
    "native_all_workers_repeats_byte_identity": len(native_hashes) == 1,
    "native_report_sha256": native_hashes,
    "max_abs_diff": max(row["parity"]["max_abs_diff"] for row in rows),
    "max_relative_diff": max(row["parity"]["max_relative_diff"] for row in rows),
    "max_scaled_abs_diff": max(row["parity"]["max_scaled_abs_diff"] for row in rows),
    "benchmark": summaries, "runs": rows,
    "scope": "This archived G5 input and diagnostic only; the original corridor failure remains."
}
with (ROOT / "parity_receipt.json").open("x") as out:
    json.dump(receipt, out, indent=2, allow_nan=False)
    out.write("\n")
print(json.dumps({k: v for k, v in receipt.items() if k != "runs"}, indent=2))
if not receipt["pass"]:
    print(json.dumps([{"arm": r["arm"], "repeat": r["repeat"], "failures": r["parity"]["failures"]}
                      for r in rows if not r["parity"]["pass"]], indent=2))
raise SystemExit(0 if receipt["pass"] else 1)
