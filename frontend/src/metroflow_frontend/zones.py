"""Districts of a city for the map: blocks joined across local streets.

A zone is a connected group of blocks that no collector or arterial separates, that is a cell of
the city's main-road network. Every city input has the blocks and the street hierarchy this needs.
For a city made by the fabric generator, its receipt names the district each zone lies in: the
land use drawn for it, its band of distance from the centre and the mapped town whose statistics
gave its blocks (aggregates; no mapped geometry).
"""
from collections import defaultdict

FABRIC_RECEIPT = "metroflow_fabric_city_receipt_v1"
BANDS = ("inner", "middle", "outer")


def _inside(p, ring):
    x, y = p
    hit = False
    for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            hit = not hit
    return hit


def city_zones(city, receipt=None):
    """Zones of `city` (a native city input) as a list of dicts, central zones first."""
    if receipt is not None:
        if receipt.get("schema") != FABRIC_RECEIPT:
            raise ValueError("zone receipt is not a fabric city receipt")
        if receipt.get("identity") != city["identity"]:
            raise ValueError("zone receipt belongs to a different city")
    hierarchy = {}
    for s in city.get("roadmap", {}).get("sections", []):
        hierarchy[frozenset((s["start"], s["end"]))] = s["hierarchy"]
    blocks = city.get("blocks", [])
    parent = list(range(len(blocks)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    owner = {}
    edges_of = []
    for i, b in enumerate(blocks):
        ring = b["boundary"]
        mine = []
        for a, c in zip(ring, ring[1:] + ring[:1]):
            if a == c:
                continue
            key = frozenset((a, c))
            mine.append(key)
            if hierarchy.get(key) != "local":
                continue
            if key in owner:
                ra, rb = find(i), find(owner[key])
                if ra != rb:
                    parent[max(ra, rb)] = min(ra, rb)
            else:
                owner[key] = i
        edges_of.append(mine)
    groups = defaultdict(list)
    for i in range(len(blocks)):
        groups[find(i)].append(i)
    total = sum(b["area_m2"] for b in blocks) or 1.0
    cx = sum(b["xy"][0] * b["area_m2"] for b in blocks) / total
    cy = sum(b["xy"][1] * b["area_m2"] for b in blocks) / total
    zones = []
    for members in groups.values():
        area = sum(blocks[i]["area_m2"] for i in members)
        x = sum(blocks[i]["xy"][0] * blocks[i]["area_m2"] for i in members) / area
        y = sum(blocks[i]["xy"][1] * blocks[i]["area_m2"] for i in members) / area
        by_use = defaultdict(float)
        for i in members:
            by_use[blocks[i]["use"]] += blocks[i]["area_m2"]
        count = defaultdict(int)
        for i in members:
            for key in edges_of[i]:
                count[key] += 1
        # the zone's outline: block edges that no other block of the zone shares
        outline = sorted(sorted(key) for key, n in count.items() if n == 1)
        largest = max(members, key=lambda i: blocks[i]["area_m2"])
        mix = sorted(((u, a / area) for u, a in by_use.items()), key=lambda x: (-x[1], x[0]))[:3]
        zones.append({"blocks": sorted(blocks[i]["id"] for i in members), "area_m2": area, "mix": [[u, round(x, 4)] for u, x in mix],
                      "residents": sum(blocks[i]["residents"] for i in members),
                      "jobs": sum(blocks[i]["jobs"] for i in members),
                      "use": max(sorted(by_use), key=lambda u: by_use[u]), "label_xy": [x, y],
                      "outline": outline, "_anchor": blocks[largest]["xy"], "_r": (x - cx) ** 2 + (y - cy) ** 2})
    zones.sort(key=lambda z: (z["_r"], z["blocks"][0]))
    districts = []
    if receipt is not None:
        districts = [(z, [tuple(p) for p in z["ring"]]) for z in receipt["zones"]]
    for k, z in enumerate(zones):
        z["id"] = f"Z{k + 1}"
        anchor = z.pop("_anchor")
        z.pop("_r")
        z["district"] = None
        for d, ring in districts:
            if _inside(anchor, ring):
                z["district"] = {"class": d["class"], "band": BANDS[min(d["band"], 2)], "donor_town": d["donor_town"], "receipt_zone": d["id"]}
                break
    return zones
