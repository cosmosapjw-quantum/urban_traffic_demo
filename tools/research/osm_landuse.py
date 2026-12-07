#!/usr/bin/env python3
"""Land-use areas of the study windows, for the block land-use statistics of street_fabric.py.

usage: osm_landuse.py REGION_PBF EXTRACT_KEY CITIES_JSON WINDOW_DIR

For every city of the extract whose window <key>.json.gz (osm_extract.py) is in WINDOW_DIR,
the land-use areas (closed ways and multipolygon relations) that reach the window are written
to WINDOW_DIR/<key>.landuse.json.gz in the local metres of that window. Raw geometry: never
committed; street_fabric.py reduces it to block shares.

Classes, drawn later in this order so that the more specific one wins where areas overlap:
  farm, forest, residential, commercial, industrial, civic, open, water
"""
import gzip
import json
import math
import sys

import osmium

EARTH_M = 6371008.8
ORDER = ("farm", "forest", "residential", "commercial", "industrial", "civic", "open", "water")


def classify(tags):
    lu, le, am, na = tags.get("landuse"), tags.get("leisure"), tags.get("amenity"), tags.get("natural")
    if na in ("water", "wetland") or lu in ("reservoir", "basin"):
        return "water"
    if le in ("park", "garden", "pitch", "playground", "sports_centre", "stadium", "golf_course", "recreation_ground",
              "nature_reserve", "common", "track", "dog_park") or lu in ("grass", "recreation_ground", "cemetery", "village_green", "allotments"):
        return "open"
    if am in ("school", "university", "college", "hospital", "kindergarten", "townhall", "courthouse", "prison", "clinic") \
            or lu in ("education", "institutional", "religious", "military"):
        return "civic"
    if lu in ("industrial", "railway", "port", "quarry", "landfill", "depot") or tags.get("man_made") == "works":
        return "industrial"
    if lu in ("commercial", "retail") or am == "marketplace":
        return "commercial"
    if lu == "residential":
        return "residential"
    if lu in ("forest",) or na in ("wood", "scrub", "heath", "grassland"):
        return "forest"
    if lu in ("farmland", "farmyard", "meadow", "orchard", "vineyard", "greenhouse_horticulture", "plant_nursery"):
        return "farm"
    return None


def main(pbf, extract, cities_path, win_dir):
    cities = [c for c in json.load(open(cities_path)) if c["extract"] == extract]
    windows = []
    for c in cities:
        try:
            with gzip.open(f"{win_dir}/{c['key']}.json.gz", "rb") as f:
                w = json.load(f)
        except FileNotFoundError:
            continue
        lat0, lon0 = w["centre"]
        half = float(w["half_m"])
        dlat = math.degrees((half + 400.0) / EARTH_M)
        dlon = dlat / math.cos(math.radians(lat0))
        windows.append({"key": c["key"], "lat0": lat0, "lon0": lon0, "cos": math.cos(math.radians(lat0)),
                        "box": (lon0 - dlon, lat0 - dlat, lon0 + dlon, lat0 + dlat), "areas": []})
    if not windows:
        raise SystemExit("no window of this extract")
    west = min(w["box"][0] for w in windows)
    south = min(w["box"][1] for w in windows)
    east = max(w["box"][2] for w in windows)
    north = max(w["box"][3] for w in windows)

    def local(w, lon, lat):
        return [round(EARTH_M * math.radians(lon - w["lon0"]) * w["cos"], 1), round(EARTH_M * math.radians(lat - w["lat0"]), 1)]

    counts = {}
    for o in osmium.FileProcessor(pbf).with_areas():
        if not o.is_area():
            continue
        cls = classify(o.tags)
        if cls is None:
            continue
        rings = []
        for outer in o.outer_rings():
            pts = [(n.lon, n.lat) for n in outer if n.location.valid()]
            inner = [[(n.lon, n.lat) for n in r if n.location.valid()] for r in o.inner_rings(outer)]
            if len(pts) >= 4:
                rings.append((pts, [r for r in inner if len(r) >= 4]))
        if not rings:
            continue
        lons = [p[0] for pts, _ in rings for p in pts]
        lats = [p[1] for pts, _ in rings for p in pts]
        lo, hi, la, ha = min(lons), max(lons), min(lats), max(lats)
        if hi < west or lo > east or ha < south or la > north:
            continue
        for w in windows:
            b = w["box"]
            if hi < b[0] or lo > b[2] or ha < b[1] or la > b[3]:
                continue
            for pts, inner in rings:
                w["areas"].append({"c": cls, "o": [v for p in pts for v in local(w, *p)],
                                   "i": [[v for p in r for v in local(w, *p)] for r in inner]})
                counts[cls] = counts.get(cls, 0) + 1
    for w in windows:
        out = {"schema": "metroflow_osm_landuse_v1", "key": w["key"], "extract": extract, "classes": list(ORDER),
               "attribution": "© OpenStreetMap contributors, ODbL 1.0", "areas": w["areas"]}
        with gzip.open(f"{win_dir}/{w['key']}.landuse.json.gz", "wb", compresslevel=6) as f:
            f.write(json.dumps(out, separators=(",", ":")).encode())
        by = {}
        for a in w["areas"]:
            by[a["c"]] = by.get(a["c"], 0) + 1
        print(json.dumps({"key": w["key"], "areas": len(w["areas"]), "by_class": by}))


if __name__ == "__main__":
    main(*sys.argv[1:5])
