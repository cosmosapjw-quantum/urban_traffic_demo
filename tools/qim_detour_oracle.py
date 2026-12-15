#!/usr/bin/env python3
"""Check detour geometry against manifest arcs, turns and closure windows.

Usage: python3 tools/qim_detour_oracle.py MANIFEST MM_INPUT
Exit 0 for a clean check, 1 for a failed contract, and 2 for unreadable or malformed input.
"""
import argparse
from collections import Counter
import json
import math
import sys


def require(condition, message):
    if not condition:
        raise ValueError(message)


def array(value, label):
    require(isinstance(value, list), f"{label}: expected an array")
    return value


def index(value, size, label):
    require(type(value) is int and 0 <= value < size, f"{label}: invalid index {value!r}")
    return value


def names(value, label):
    items = array(value, label)
    require(all(isinstance(x, str) and x for x in items), f"{label}: expected string IDs")
    require(len(set(items)) == len(items), f"{label}: duplicate ID")
    return items


def window(cell, start, end, size):
    index(cell, size, "closure cell")
    require(all(type(t) in (float, int) and math.isfinite(t) for t in (start, end))
            and start < end, "invalid closure interval")
    return (cell, start, end)


def check(manifest, mm):
    st = manifest["static"]
    links = names(st["link_ids"], "link_ids")
    nodes = names(mm["nodes"], "nodes")
    by_id = {name: i for i, name in enumerate(links)}
    arcs = {}
    for link, tail, head in array(st["route_arcs"], "route_arcs"):
        require(link in by_id and link not in arcs and isinstance(tail, str) and isinstance(head, str),
                "malformed or duplicate route arc")
        arcs[link] = (tail, head)
    require(len(arcs) == len(links), "missing route arc")
    ends = [arcs[link] for link in links]

    def cell(value):
        return index(value, len(links), "cell")

    def turn_index(value):
        return by_id[value] if isinstance(value, str) else cell(value)

    turns = {(turn_index(a), turn_index(b)) for a, b in array(st["allowed_turns"], "allowed_turns")}
    require(all(ends[a][1] == ends[b][0] for a, b in turns), "disconnected allowed turn in manifest")
    schema = mm["schema"]
    require(schema in ("qim_multimodal_input_v1", "qim_multimodal_input_v1+bus_detour"), "unknown mm schema")
    detour_mode = schema.endswith("+bus_detour")
    problems = []
    if mm["manifest_static_identity"] != st["identity"]:
        problems.append("manifest static identity mismatch")
    expected = Counter()
    for c, t0, t1, factor in array(st["windows"], "windows"):
        require(type(factor) in (float, int) and math.isfinite(factor), "invalid window factor")
        if factor == 0:
            expected[window(c, t0, t1, len(links))] += 1
    records = array(mm["closures"] if detour_mode else mm.get("closures", []), "closures")
    actual = Counter(window(c, t0, t1, len(links)) for c, t0, t1 in records)
    if actual != (expected if detour_mode else Counter()):
        problems.append("closure windows mismatch")
    closed = {c for c, _, _ in expected}
    detours = interrupted = 0
    lines = array(mm["service"]["lines"], "lines")
    for line in lines:
        identifier = line["id"]
        stops = [nodes[index(x, len(nodes), "stop")] for x in array(line["stops"], "stops")]
        legs = [[cell(c) for c in array(leg, "scheduled leg")] for leg in array(line["legs"], "legs")]
        require(legs and len(stops) == len(legs) + 1 and all(legs), f"{identifier}: bad scheduled legs")
        seen = set()
        for k, sequence in array(line.get("detours", []), "detours"):
            index(k, len(legs), "detour leg")
            cells = [cell(c) for c in array(sequence, "detour route")]
            require(cells and k not in seen, f"{identifier} leg {k}: empty or duplicate detour")
            seen.add(k)
            detours += 1
            checks = {
                "endpoints": (ends[cells[0]][0], ends[cells[-1]][1]) == (stops[k], stops[k + 1]),
                "inner turns": all(pair in turns for pair in zip(cells, cells[1:])),
                "previous junction": k == 0 or (legs[k - 1][-1], cells[0]) in turns,
                "next junction": k + 1 == len(legs) or (cells[-1], legs[k + 1][0]) in turns,
                "avoids closures": closed.isdisjoint(cells),
            }
            problems.extend(f"{identifier} leg {k}: {key}" for key, passed in checks.items() if not passed)
        for k in array(line.get("interrupted_legs", []), "interrupted_legs"):
            index(k, len(legs), "interrupted leg")
            require(k not in seen, f"{identifier} leg {k}: duplicate or both detour and interruption")
            seen.add(k)
            interrupted += 1
        affected = {k for k, leg in enumerate(legs) if not closed.isdisjoint(leg)} if detour_mode else set()
        if affected != seen:
            problems.append(f"{identifier}: detour/interruption coverage mismatch")

    summary = mm.get("bus_detour")
    if summary is not None:
        counts = (summary["detoured_legs"], summary["interrupted_legs"])
        require(all(type(x) is int and x >= 0 for x in counts), "invalid detour summary counts")
        if counts != (detours, interrupted):
            problems.append("summary counts mismatch")
    return {"detours": detours, "interrupted": interrupted, "violations": problems}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=argparse.FileType("r", encoding="utf-8"))
    parser.add_argument("input", type=argparse.FileType("r", encoding="utf-8"))
    args = parser.parse_args()
    try:
        result = check(json.load(args.manifest), json.load(args.input))
    except (KeyError, IndexError, TypeError, ValueError, AttributeError, OSError, OverflowError) as error:
        print(f"malformed input: {error}", file=sys.stderr)
        return 2
    print(json.dumps(result, ensure_ascii=False))
    return int(bool(result["violations"]))


if __name__ == "__main__":
    sys.exit(main())
