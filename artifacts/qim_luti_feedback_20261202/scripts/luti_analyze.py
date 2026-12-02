#!/usr/bin/env python3
"""Render native LUTI epoch and twin records. Usage: luti_analyze.py LUTI_DIR OUT.json CAMPAIGN...."""
import sys

from native_report import report, save


def main(directory, output, *names):
    result = report("epochs", directory, names)
    save(output, result)
    for name in names:
        for e in result["campaigns"][name]["epochs"]:
            g = e.get("decision_next") or {}
            car = e["car_outward_mean_s"]
            print(name, e["epoch"], e["population"], e["pending_inmigrants"], round(e["realized_p1800"], 4),
                  round(e["realized_completion_probability"], 4), round(car, 1) if car is not None else None,
                  e["transit"]["completed"], g.get("placed"), g.get("projects"), g.get("blocks_receiving"),
                  round(g.get("herfindahl", 0), 3), e["day_wall_s"], round(e["day_rss_gib"] or 0, 2))
    for name in names:
        if name in result["twins"]:
            print("twin", name, [(r["epoch"], r["residents_moved"], r["blocks_differing"])
                                 for r in result["twins"][name]])


if __name__ == "__main__":
    main(*sys.argv[1:])
