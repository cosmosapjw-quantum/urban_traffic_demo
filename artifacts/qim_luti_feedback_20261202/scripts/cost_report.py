#!/usr/bin/env python3
"""Render native launch-time and RSS summaries. Usage: cost_report.py LUTI_DIR OUT.json."""
import sys

from native_report import report, save


def main(directory, output):
    result = report("cost", directory)
    save(output, result["campaigns"])
    a = result["aggregate"]
    days = a["day_wall"] or {}
    steps = a["step_wall"] or {}
    totals = a["total_wall"] or {}
    cpu = a["day_cpu"] or {}
    rss = a["peak_rss_gib"] or {}
    print("campaigns", len(result["campaigns"]), "days", days.get("n", 0), "steps", steps.get("n", 0))
    print("day wall s min/median/max", days.get("min"), days.get("median_upper"), days.get("max"),
          "day cpu s median/max", cpu.get("median_upper"), cpu.get("max"))
    print("step wall s min/median/max", steps.get("min"), steps.get("median_upper"), steps.get("max"))
    print("campaign total wall s min/median/max", totals.get("min"), totals.get("median_upper"),
          totals.get("max"), "sum", a["sum_s"])
    print("peak rss GiB max", rss.get("max"))


if __name__ == "__main__":
    main(*sys.argv[1:])
