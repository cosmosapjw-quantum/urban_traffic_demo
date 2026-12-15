#!/usr/bin/env python3
"""Place the street fabric of a generated city inside the range of a group of mapped towns.

usage: fabric_envelope.py FABRIC_DIR GROUP GENERATED_FABRIC_JSON [OUT_JSON]

FABRIC_DIR holds the fingerprints of the mapped towns (street_fabric.py osm ...), one
<key>.json per town. GROUP is a name of GROUPS below or `all`. For every statistic the
range of the group is [min, max] over its towns, widened by 10 % of its width on each side;
the output says where the generated city lies and gives the median of the group. A comparison, not a fit: the generator never
reads these files.
"""
import glob
import json
import os
import sys

GROUPS = {
    "compact": ["kr_tongyeong", "kr_jeongeup", "kr_gongju", "kr_sokcho", "kr_yeongju", "kr_miryang", "kr_gimcheon", "es_caceres", "es_badajoz", "uy_salto"],
    "finegrain": ["jp_marugame", "jp_niihama", "jp_saijo", "np_bhaktapur", "tn_kairouan"],
    "estates": ["gb_bath", "gb_lincoln", "gb_cambridge"],
    "gridiron": ["us_boulder", "us_greeley", "us_pueblo", "us_santa_fe", "us_las_cruces", "us_lawrence", "us_topeka", "us_manchester_nh", "us_nashua"],
    "mixed": ["de_tuebingen", "de_reutlingen", "de_ulm", "ee_tartu", "lu_luxembourg", "fr_limoges", "nl_delft", "nl_gouda", "nl_zoetermeer"],
}
STATISTICS = [
    ("junctions per km2", lambda s: s["size"]["junctions_per_km2"]),
    ("street km per km2", lambda s: s["size"]["street_km_per_km2"]),
    ("segment median m", lambda s: s["segment_length_m"]["p50"]),
    ("segment length CV", lambda s: s["segment_length_m"]["cv"]),
    ("segments under 26 m", lambda s: s["segment_length_m"]["share_under_26"]),
    ("segments under 50 m", lambda s: s["segment_length_m"]["share_under_50"]),
    ("dead-end share", lambda s: s["degree"]["dead_end_share"]),
    ("three-way share", lambda s: s["degree"]["three_way_share"]),
    ("four-way share", lambda s: s["degree"]["four_way_share"]),
    ("block median m2", lambda s: s["blocks"]["net_area_m2"]["p50"]),
    ("block p90 m2", lambda s: s["blocks"]["net_area_m2"]["p90"]),
    ("block area Gini", lambda s: s["blocks"]["gini"]),
    ("block depth median m", lambda s: s["blocks"]["depth_m"]["p50"]),
    ("block elongation median", lambda s: s["blocks"]["elongation"]["p50"]),
    ("block elongation p90", lambda s: s["blocks"]["elongation"]["p90"]),
    ("land to street p90 m", lambda s: s["block_land_distance_to_street_m"]["p90"]),
    ("orientation order", lambda s: s["orientation"]["order"]),
    ("local orientation order", lambda s: s["orientation_local_1km"]["order_mean"]),
    ("local four-fold order", lambda s: s["orientation_local_1km"]["psi4_mean"]),
    ("stroke median m", lambda s: s["strokes"]["p50"]),
    ("stroke p90 m", lambda s: s["strokes"]["p90"]),
    ("length in strokes over 1 km", lambda s: s["strokes"]["length_share_over_1000"]),
    ("T junctions straight within 15 deg", lambda s: s["junction_geometry"]["three_way"]["share_through_within_15"]),
    ("corners under 60 deg", lambda s: s["junction_geometry"]["share_corners_under_60"]),
    ("segments with sinuosity over 1.05", lambda s: s["sinuosity"]["share_over_1.05"]),
    ("main road share of length", lambda s: s["main"]["length_share"]),
    ("main cell median ha", lambda s: s["main_road_cells"]["area_ha"]["p50"]),
]


def main(directory, group, generated, out=None):
    keys = sorted(os.path.basename(f)[:-5] for f in glob.glob(directory + "/*.json")) if group == "all" else GROUPS[group]
    towns = {}
    for k in keys:
        path = f"{directory}/{k}.json"
        if os.path.exists(path):
            o = json.load(open(path))
            if o.get("source") == "openstreetmap":
                towns[k] = o["networks"]["street"]
    g = json.load(open(generated))["networks"]["street"]
    rows, inside = [], 0
    for name, f in STATISTICS:
        values = []
        for s in towns.values():
            try:
                values.append(f(s))
            except KeyError:
                pass
        try:
            x = f(g)
        except KeyError:
            x = None
        lo, hi = min(values), max(values)
        ordered = sorted(values)
        median = ordered[len(ordered) // 2] if len(ordered) % 2 else 0.5 * (ordered[len(ordered) // 2 - 1] + ordered[len(ordered) // 2])
        pad = 0.1 * (hi - lo)
        ok = x is not None and lo - pad <= x <= hi + pad
        inside += ok
        rows.append({"statistic": name, "generated": x, "group_min": lo, "group_median": median, "group_max": hi, "inside": ok,
                     "position": None if x is None or hi == lo else (x - lo) / (hi - lo)})
    result = {"schema": "metroflow_fabric_envelope_v1", "group": group, "towns": sorted(towns), "inside": inside, "of": len(rows), "rows": rows}
    if out:
        json.dump(result, open(out, "w"), indent=1)
    print(f"{group}: {inside} of {len(rows)} inside ({len(towns)} towns)")
    for r in rows:
        x = "-" if r["generated"] is None else f"{r['generated']:.3g}"
        print(f"  {'ok ' if r['inside'] else 'OUT'} {r['statistic']:<36} {x:>8}   [{r['group_min']:.3g}, {r['group_max']:.3g}]  median {r['group_median']:.3g}")
    return result


if __name__ == "__main__":
    main(*sys.argv[1:5])
