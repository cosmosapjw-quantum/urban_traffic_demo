#!/usr/bin/env python3
"""Cut square windows around named places out of a regional OpenStreetMap extract.

usage: osm_extract.py REGION_PBF EXTRACT_KEY CITIES_JSON OUT_DIR [HALF_SIZE_M]

REGION_PBF   a Geofabrik regional extract (static file; never committed to this repository)
EXTRACT_KEY  the Geofabrik path of that file, e.g. asia/south-korea
CITIES_JSON  the study sample: [{"key", "extract", "names": [...], "centre"?: [lat, lon]}, ...]
OUT_DIR      receives one <key>.json.gz per city of this extract (raw geometry: not committed either)

The centre of a window is the place node (place=city|town) whose name, name:en or int_name
is listed for the city, unless the sample gives a centre. Coordinates are local metres on an
equirectangular plane through the centre (error below 0.1 % inside an 8 km window).

Needs pyosmium. The output keeps OpenStreetMap node identifiers, so that the street topology
is the mapped one: two ways meet only where they share a node.
"""
import gzip
import hashlib
import json
import math
import sys

import osmium

EARTH_M = 6371008.8
WAY_KEYS = ("highway", "railway", "waterway", "natural")
KEEP = ("highway", "service", "access", "motor_vehicle", "junction", "oneway", "bridge", "tunnel", "layer", "lanes",
        "area", "footway", "railway", "waterway", "natural", "water")
POINT_VALUES = ("traffic_signals", "mini_roundabout", "turning_circle")


def main(pbf, extract, cities_path, out_dir, half="4000"):
    half = float(half)
    cities = [c for c in json.load(open(cities_path)) if c["extract"] == extract]
    if not cities:
        raise SystemExit("no city of the sample uses this extract")
    wanted = {name: c["key"] for c in cities if "centre" not in c for name in c["names"]}
    found = {}
    if wanted:
        nodes = osmium.FileProcessor(pbf, osmium.osm.NODE).with_filter(osmium.filter.KeyFilter("place"))
        for o in nodes:
            if o.tags.get("place") not in ("city", "town"):
                continue
            names = {o.tags.get(k) for k in ("name", "name:en", "int_name", "name:ko", "name:ja")}
            for name in names & wanted.keys():
                population = o.tags.get("population")
                row = {"node": o.id, "lat": o.location.lat, "lon": o.location.lon, "place": o.tags.get("place"),
                       "name": o.tags.get("name"), "population": population, "population_date": o.tags.get("population:date")}
                found.setdefault(wanted[name], []).append(row)
    windows = []
    for c in cities:
        if "centre" in c:
            place = {"lat": c["centre"][0], "lon": c["centre"][1], "place": "given", "name": c["names"][0], "population": None}
        else:
            rows = found.get(c["key"], [])
            if not rows:
                print(json.dumps({"key": c["key"], "error": "no place node carries one of the names"}))
                continue
            rows.sort(key=lambda r: (r["place"] != "city", -float(r["population"] or 0) if (r["population"] or "0").replace(".", "").isdigit() else 0, r["node"]))
            place = dict(rows[0], candidates=len(rows))
        lat0, lon0 = place["lat"], place["lon"]
        dlat = math.degrees((half + 400.0) / EARTH_M)
        dlon = dlat / math.cos(math.radians(lat0))
        windows.append({"city": c, "place": place, "lat0": lat0, "lon0": lon0, "cos": math.cos(math.radians(lat0)),
                        "box": (lon0 - dlon, lat0 - dlat, lon0 + dlon, lat0 + dlat), "ways": [], "points": []})
    if not windows:
        raise SystemExit("no window")
    west = min(w["box"][0] for w in windows)
    south = min(w["box"][1] for w in windows)
    east = max(w["box"][2] for w in windows)
    north = max(w["box"][3] for w in windows)

    def local(w, lon, lat):
        return (round(EARTH_M * math.radians(lon - w["lon0"]) * w["cos"], 2), round(EARTH_M * math.radians(lat - w["lat0"]), 2))

    stream = osmium.FileProcessor(pbf, osmium.osm.NODE | osmium.osm.WAY).with_locations().with_filter(osmium.filter.KeyFilter(*WAY_KEYS))
    for o in stream:
        if o.is_node():
            if o.tags.get("highway") in POINT_VALUES:
                lon, lat = o.location.lon, o.location.lat
                if west <= lon <= east and south <= lat <= north:
                    for w in windows:
                        b = w["box"]
                        if b[0] <= lon <= b[2] and b[1] <= lat <= b[3]:
                            w["points"].append([o.tags.get("highway"), o.id, *local(w, lon, lat)])
            continue
        tags = o.tags
        if "highway" not in tags and tags.get("railway") not in ("rail", "light_rail", "subway", "tram") \
                and tags.get("waterway") not in ("river", "canal", "stream") and tags.get("natural") not in ("water", "coastline"):
            continue
        refs = [(n.ref, n.location.lon, n.location.lat) for n in o.nodes if n.location.valid()]
        if len(refs) < 2:
            continue
        lons = [r[1] for r in refs]
        lats = [r[2] for r in refs]
        lo, hi, la, ha = min(lons), max(lons), min(lats), max(lats)
        if hi < west or lo > east or ha < south or la > north:
            continue
        kept = {k: tags.get(k) for k in KEEP if k in tags}
        for w in windows:
            b = w["box"]
            if hi < b[0] or lo > b[2] or ha < b[1] or la > b[3]:
                continue
            xy = []
            for _, lon, lat in refs:
                xy.extend(local(w, lon, lat))
            w["ways"].append({"id": o.id, "t": kept, "n": [r[0] for r in refs], "xy": xy})
    header = osmium.io.Reader(pbf).header()
    stamp = header.get("osmosis_replication_timestamp") or header.get("timestamp")
    for w in windows:
        c = w["city"]
        out = {"schema": "metroflow_osm_window_v1", "key": c["key"], "names": c["names"], "extract": extract,
               "extract_timestamp": stamp, "place": w["place"], "centre": [w["lat0"], w["lon0"]], "half_m": half,
               "attribution": "© OpenStreetMap contributors, ODbL 1.0", "ways": w["ways"], "points": w["points"]}
        raw = json.dumps(out, separators=(",", ":"), ensure_ascii=False).encode()
        path = f"{out_dir}/{c['key']}.json.gz"
        with gzip.open(path, "wb", compresslevel=6) as f:
            f.write(raw)
        print(json.dumps({"key": c["key"], "place": w["place"], "ways": len(w["ways"]), "highways": sum("highway" in x["t"] for x in w["ways"]),
                          "signals": sum(p[0] == "traffic_signals" for p in w["points"]), "sha256": hashlib.sha256(raw).hexdigest()[:16]}, ensure_ascii=False))


if __name__ == "__main__":
    main(*sys.argv[1:6])
