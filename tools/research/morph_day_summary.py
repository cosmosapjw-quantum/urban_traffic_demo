#!/usr/bin/env python3
"""Compact summary of one QIM day on a generated city: ledgers from the receipt, car trip
statistics recomputed from the trip table (not copied from the receipt), 5-minute series.

usage: morph_day_summary.py RECEIPT_JSON TRIPS_CSV REGIME_JSON OUT_JSON
"""
import csv
import json
import math
import sys


def quantile(values, q):
    if not values:
        return None
    x = q * (len(values) - 1)
    i = int(math.floor(x))
    j = min(i + 1, len(values) - 1)
    return values[i] + (x - i) * (values[j] - values[i])


def stats(values):
    values = sorted(values)
    if not values:
        return {"n": 0}
    return {"n": len(values), "mean": math.fsum(values) / len(values), "p50": quantile(values, 0.5), "p90": quantile(values, 0.9),
            "p95": quantile(values, 0.95), "p99": quantile(values, 0.99), "max": values[-1]}


def main(receipt_path, trips_path, regime_path, out_path):
    day = json.load(open(receipt_path))
    horizon = day["state_digests"][-1]["time_s"]
    slots = int(horizon // 300)
    entered, left = [0] * slots, [0] * slots
    road, door, delay, ratio = [], [], [], []
    histogram = [0] * 121  # road time, 30 s bins, last bin = 3600 s and more
    cars = switched_departure = switched_enroute = unfinished = 0
    with open(trips_path, newline="") as f:
        for row in csv.DictReader(f):
            if row["mode"] != "0":
                continue
            cars += 1
            switched_departure += row["dep_switch"] != "0"
            switched_enroute += row["enroute_switches"] != "0"
            offered, out, done = float(row["offered"]), float(row["exit"]), float(row["complete"])
            begin = float(row["entered"]) if row["entered"] not in ("", "nan", "NaN") else float("nan")
            if not (math.isfinite(out) and math.isfinite(done) and 0 <= out <= horizon):
                unfinished += 1
                if math.isfinite(begin) and begin < horizon:
                    entered[min(int(begin // 300), slots - 1)] += 1
                continue
            entered[min(int(begin // 300), slots - 1)] += 1
            left[min(int(out // 300), slots - 1)] += 1
            free = float(row["final_free_s"])
            road.append(out - offered)
            door.append(done - float(row["release"]))
            delay.append(out - offered - free)
            ratio.append((out - offered) / free)
            histogram[min(int((out - offered) // 30), 120)] += 1
    on_road, stock = [], 0
    for a, b in zip(entered, left):
        stock += a - b
        on_road.append(stock)
    mm = day.get("multimodal", {}).get("by_mode", {})
    summary = {
        "schema": "metroflow_morph_day_summary_v1",
        "run_spec": day["run_spec"],
        "manifest_sha256": day["manifest_sha256"],
        "final_state_sha256": day["state_digests"][-1]["sha256"],
        "step_s": day["step_s"],
        "wall_s": day["wall_s"],
        "peak_rss_bytes": day["peak_rss_bytes"],
        "calendar_legs": day["calendar_legs"],
        "unique_paths": day["unique_paths"],
        "persons": day["persons"],
        "vehicles": day["vehicles"],
        "max_vehicles_on_road": day["max_atoms_on_road"],
        "route_choice": day["route_choice"]["counters"],
        "regime": json.load(open(regime_path)),
        "hourly": [{k: h[k] for k in ("hour", "admissions", "sinks", "transfers", "max_atoms_on_road", "max_pending")} for h in day["hourly"]],
        "car_trips": {"count": cars, "unfinished": unfinished, "switched_at_departure": switched_departure, "switched_en_route": switched_enroute,
                      "road_offer_to_exit_s": stats(road), "release_to_completion_s": stats(door), "delay_over_free_s": stats(delay),
                      "road_time_over_free_time": stats(ratio), "road_time_histogram_30s": histogram},
        "cars_entering_per_5_min": entered,
        "cars_leaving_per_5_min": left,
        "cars_on_road_at_5_min_ends": on_road,
        "multimodal": {m: {k: v[k] for k in ("requested", "completed", "unreachable", "door_to_door_s") if k in v} for m, v in mm.items() if isinstance(v, dict) and "requested" in v},
        "transit_detail": {k: mm["transit"][k] for k in ("persons_denied_at_least_once", "rides_per_completed_trip", "realized_minus_planned_arrival_s") if "transit" in mm and k in mm["transit"]},
        "bus": day["product"]["bus"],
        "freight": {k: day["freight"][k] for k in ("consignments", "consignments_delivered") if k in day["freight"]},
    }
    json.dump(summary, open(out_path, "w"), separators=(",", ":"))
    print(json.dumps({"cars": cars, "unfinished": unfinished, "road_mean_s": summary["car_trips"]["road_offer_to_exit_s"].get("mean"),
                      "verdict": summary["regime"]["verdict"]}))


if __name__ == "__main__":
    main(*sys.argv[1:5])
