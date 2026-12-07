#!/usr/bin/env python3
"""Generated against mapped street fabric at one scale: five town types, generated (top) and
one mapped town of the type's group (bottom), 1.6 km windows around the densest point.
Rendered where the mapped extracts are, because the geometry may not leave this machine.

usage: morph_map_figure.py OUT_PNG ENVELOPE_DIR
   ENVELOPE_DIR/<type>/c.json are the generated cities (as written by g2_eval); MORPH_RAW/osm/win/<key>.json.gz the mapped windows.
"""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import street_fabric as sf  # noqa: E402
import matplotlib  # noqa: E402

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
from matplotlib.collections import LineCollection  # noqa: E402

R = os.environ.get("MORPH_RAW", "/home/cosmosapjw/metroflow_city_morphology_raw_20261207")  # holds osm/win/<key>.json.gz (not in the repository)
PAIRS = [("compact", "kr_gimcheon", "Gimcheon"), ("finegrain", "jp_marugame", "Marugame"), ("estates", "gb_lincoln", "Lincoln"),
         ("gridiron", "us_lawrence", "Lawrence"), ("mixed", "de_tuebingen", "Tübingen")]
HALF = 800.0
MAIN, LOCAL = ("#b5341f", 1.0), ("#30343b", 0.45)


def panel(ax, kind, path):
    ways, half, meta = (sf.load_osm if kind == "osm" else sf.load_city)(path)
    keep = [w for w in ways if (sf.member(w["tags"], "street") if kind == "osm" else True)]
    g = sf.build_graph(keep, half)
    dens = sf.junction_density(g, half, 500.0)
    iy, ix = np.unravel_index(int(np.argmax(dens)), dens.shape)
    cx, cy = (ix + 0.5) * sf.GRID_M - half, (iy + 0.5) * sf.GRID_M - half
    main = [w["xy"] for w in keep if (w["cls"] in sf.MAIN if kind == "osm" else w["cls"] in ("primary", "tertiary"))]
    local = [w["xy"] for w in keep if not (w["cls"] in sf.MAIN if kind == "osm" else w["cls"] in ("primary", "tertiary"))]
    ax.add_collection(LineCollection(local, colors=LOCAL[0], linewidths=LOCAL[1]))
    ax.add_collection(LineCollection(main, colors=MAIN[0], linewidths=MAIN[1]))
    ax.set_xlim(cx - HALF, cx + HALF)
    ax.set_ylim(cy - HALF, cy + HALF)
    ax.set_aspect("equal")
    ax.set_xticks([])
    ax.set_yticks([])
    for s in ax.spines.values():
        s.set_linewidth(0.5)


def main(out, env_dir):
    plt.rcParams.update({"font.size": 8, "font.family": "DejaVu Sans"})
    fig, axes = plt.subplots(2, 5, figsize=(10.0, 4.9))
    for col, (style, key, name) in enumerate(PAIRS):
        panel(axes[0][col], "city", f"{env_dir}/{style}/c.json")
        panel(axes[1][col], "osm", f"{R}/osm/win/{key}.json.gz")
        axes[0][col].set_title(f"generated: {style}", fontsize=8, loc="left")
        axes[1][col].set_title(f"mapped: {name}", fontsize=8, loc="left")
    # 500 m scale bar in the first panel
    ax = axes[0][0]
    x0, x1 = ax.get_xlim()
    y0, y1 = ax.get_ylim()
    ax.plot([x0 + 60, x0 + 560], [y0 + 70, y0 + 70], color="black", lw=1.6, solid_capstyle="butt")
    ax.text(x0 + 310, y0 + 115, "500 m", ha="center", va="bottom", fontsize=7, bbox=dict(facecolor="white", edgecolor="none", pad=1.0))
    fig.text(0.01, 0.005, "Street networks in 1.6 km windows around the densest point; main roads red. Mapped data © OpenStreetMap contributors (ODbL).",
             fontsize=7, ha="left", va="bottom")
    fig.tight_layout(rect=(0, 0.035, 1, 1), w_pad=0.4, h_pad=1.6)
    fig.savefig(out, dpi=300)
    plt.close(fig)


if __name__ == "__main__":
    main(*sys.argv[1:3])
