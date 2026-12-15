"""Summarize QIM_TICK / QIM_CELLS diagnostic lines from an original-engine trace run.

Usage: python3 -I summarize_trace.py STDERR_FILE OUT_JSON [STRIDE_S]
Writes a compact JSON: per-stride tick census, final tick, and per-cell
snapshots (mass, entered, exited, speed) at every dumped time.
"""
import json
import sys

src, out = sys.argv[1], sys.argv[2]
stride = float(sys.argv[3]) if len(sys.argv) > 3 else 300.0
ticks, cells, errors = [], {}, []
with open(src, "r", encoding="utf-8", errors="replace") as fh:
    for line in fh:
        if line.startswith("QIM_TICK "):
            ticks.append(json.loads(line[9:]))
        elif line.startswith("QIM_CELLS "):
            d = json.loads(line[10:])
            cells[str(d["end"])] = d
        elif line.startswith("Error"):
            errors.append(line.strip())
series = [t for t in ticks if abs((t["end"] / stride) - round(t["end"] / stride)) < 1e-9]
peak = max(ticks, key=lambda t: t["cell_parts"]) if ticks else None
summary = {
    "source": src,
    "n_ticks": len(ticks),
    "first_end": ticks[0]["end"] if ticks else None,
    "last": ticks[-1] if ticks else None,
    "peak_parts_tick": peak,
    "errors": errors,
    "series": [
        {k: t[k] for k in ("end", "road_mass", "cell_packets", "cell_parts", "events", "node_iter_max", "node_iter_argmax")}
        for t in series
    ],
    "cells": cells,
}
json.dump(summary, open(out, "w"), indent=None, separators=(",", ":"))
print(json.dumps({k: summary[k] for k in ("n_ticks", "first_end", "errors")}))
print("last", json.dumps(summary["last"]))
for s in summary["series"][-12:]:
    print(s)
