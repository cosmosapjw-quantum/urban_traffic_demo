#!/usr/bin/env python3
"""Compare a QIM day on the dense demand calendar with the same day on its integer realization.

usage: qim_realization_compare.py DENSE_PREFIX REALIZED_PREFIX [OUT_JSON]

Each prefix names PREFIX.json (receipt), PREFIX.trips.csv (vehicle trips) and, when present,
PREFIX.mmtrips.csv (persons outside cars). The realization stores fewer legs, so leg and
route-tag indices differ by construction; every other column must be equal as text.
Exit status 1 when a trip differs.
"""
import csv
import json
import sys

# leg and route-tag indices; `parent` of a person trip is the leg index of its outward leg
INDEX_COLUMNS = {"leg", "orig_tag", "final_tag", "tag", "parent"}


def table(path_a, path_b):
    with open(path_a, newline="") as fa, open(path_b, newline="") as fb:
        ra, rb = csv.reader(fa), csv.reader(fb)
        ha, hb = next(ra), next(rb)
        if ha != hb:
            return {"header_equal": False, "dense_header": ha, "realized_header": hb}
        keep = [k for k, name in enumerate(ha) if name not in INDEX_COLUMNS]
        rows = equal = 0
        differing = {}
        largest = {}
        while True:
            a, b = next(ra, None), next(rb, None)
            if a is None or b is None:
                tail = (a is not None) + (b is not None)
                break
            rows += 1
            same = True
            for k in keep:
                if a[k] != b[k]:
                    same = False
                    differing[ha[k]] = differing.get(ha[k], 0) + 1
                    try:
                        d = abs(float(a[k]) - float(b[k]))
                        if d == d:
                            largest[ha[k]] = max(largest.get(ha[k], 0.0), d)
                    except ValueError:
                        pass
            equal += same
        return {"header_equal": True, "rows": rows, "rows_equal": equal, "extra_rows_in_one_file": tail,
                "columns_compared": [ha[k] for k in keep], "columns_not_compared": sorted(INDEX_COLUMNS & set(ha)),
                "rows_differing_by_column": differing, "largest_absolute_difference": largest}


def main(dense, realized, out=None):
    a, b = json.load(open(dense + ".json")), json.load(open(realized + ".json"))
    same_keys = ["persons", "vehicles", "car_travel_time_s", "hourly_ledger", "series_per_minute", "max_atoms_on_road", "road_totals",
                 "road_ledger_by_class", "cargo_kg", "freight", "product", "offer_entry_audit", "multimodal_by_mode", "route_counters"]

    def view(r):
        hourly = [{k: h[k] for k in ("hour", "admissions", "sinks", "transfers", "max_atoms_on_road", "max_pending")} for h in r["hourly"]]
        return {"persons": r["persons"], "vehicles": r["vehicles"], "car_travel_time_s": r["car_travel_time_s"], "hourly_ledger": hourly,
                "series_per_minute": r["series_per_minute"], "max_atoms_on_road": r["max_atoms_on_road"], "road_totals": r["road_totals"],
                "road_ledger_by_class": r["road_ledger_by_class"], "cargo_kg": r.get("cargo_kg"), "freight": r.get("freight"), "product": r.get("product"),
                "offer_entry_audit": r.get("offer_entry_audit"), "multimodal_by_mode": r.get("multimodal", {}).get("by_mode"),
                "route_counters": r.get("route_choice", {}).get("counters")}

    va, vb = view(a), view(b)
    result = {"schema": "metroflow_qim_realization_compare_v1",
              "receipt_sections_equal": {k: va[k] == vb[k] for k in same_keys},
              "calendar_legs": [a["calendar_legs"], b["calendar_legs"]], "unique_paths": [a["unique_paths"], b["unique_paths"]],
              "calendar_totals_fluid": [a["calendar_totals_fluid"], b["calendar_totals_fluid"]],
              "realization": b.get("calendar_realization"),
              "peak_rss_bytes": [a["peak_rss_bytes"], b["peak_rss_bytes"]], "wall_s": [a["wall_s"], b["wall_s"]],
              "timing_s": [a["timing_s"], b["timing_s"]],
              "final_state_sha256": [a["state_digests"][-1]["sha256"], b["state_digests"][-1]["sha256"]],
              "vehicle_trips": table(dense + ".trips.csv", realized + ".trips.csv")}
    try:
        result["person_trips"] = table(dense + ".mmtrips.csv", realized + ".mmtrips.csv")
    except FileNotFoundError:
        result["person_trips"] = None
    tables = [t for t in (result["vehicle_trips"], result["person_trips"]) if t]
    result["trips_identical"] = all(t["header_equal"] and t["rows"] == t["rows_equal"] and t["extra_rows_in_one_file"] == 0 for t in tables)
    result["receipts_identical_on_compared_sections"] = all(result["receipt_sections_equal"].values())
    text = json.dumps(result, indent=1)
    if out:
        open(out, "w").write(text)
    print(text)
    return 0 if result["trips_identical"] else 1


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:4]))
