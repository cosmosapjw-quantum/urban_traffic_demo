#!/usr/bin/env python3
"""Figure of the held-out validation of the v2 generator (from fabric_validate.py output).

usage: fabric_validation_figure.py VALIDATION_JSON OUT_PNG [BEFORE_JSON [BEFORE_LABEL]]
Each dot: median over held-out towns of D(generated city, held-out town) divided by the median of
D(held-out town, barycentre of the other towns), per statistic and family (1 = as close as a
typical town of the family); with BEFORE_JSON, that build as open grey dots joined to the new ones.
"""
import json
import sys

import numpy as np
import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
from matplotlib.lines import Line2D  # noqa: E402

FAMS = ["compact", "finegrain", "estates", "gridiron", "mixed"]
NAMES = {"compact": "compact (KR, ES, UY)", "finegrain": "fine-grain (JP, NP, TN)", "estates": "estates (GB)",
         "gridiron": "gridiron (US)", "mixed": "mixed (DE, NL, EE, LU, FR)"}
SHORT = {"compact": "compact\nKR, ES, UY", "finegrain": "fine-grain\nJP, NP, TN", "estates": "estates\nGB",
         "gridiron": "gridiron\nUS", "mixed": "mixed\nDE, NL, EE, LU, FR"}
LABEL = {"block_face_m2": "block area", "block_elongation": "block elongation", "main_cell_face_ha": "main-road cell area",
         "through_deflection_deg": "through-street deflection", "four_way_share": "four-way share", "psi4": "grid order ψ4",
         "dead_end_share": "dead-end share", "segment_length_m": "segment length", "street_km_per_km2": "street km per km²",
         "dead_end_length_m": "dead-end length", "stem_off_perpendicular_deg": "stem angle off 90°", "junctions_per_km2": "junctions per km²"}


def main(src, out, before=None, before_label=None):
    v = json.load(open(src))
    old = json.load(open(before)) if before else None
    stats = ["block_face_m2", "block_elongation", "main_cell_face_ha", "through_deflection_deg", "four_way_share", "psi4",
             "dead_end_share", "segment_length_m", "dead_end_length_m", "street_km_per_km2", "stem_off_perpendicular_deg", "junctions_per_km2"]
    ratio = lambda r, f, s: r["families"][f]["summary"][s]["ratio_generated_to_spread"]
    rev = lambda r: (r.get("provenance", {}).get("git", {}).get("revision") or "")[:8]
    plt.rcParams.update({"font.size": 8, "axes.spines.top": False, "axes.spines.right": False})
    fig, axes = plt.subplots(1, 5, figsize=(7.2, 4.2), sharey=True, layout="constrained")
    y = np.arange(len(stats))
    for ax, f in zip(axes, FAMS):
        new = np.array([ratio(v, f, s) for s in stats])
        ax.axvline(1.0, color="0.6", lw=0.8, zorder=0)
        if old is not None:
            was = np.array([ratio(old, f, s) for s in stats])
            for yi, o, n in zip(y, was, new):
                ax.plot([o, n], [yi, yi], color="0.75", lw=0.8, zorder=1)
            ax.scatter(was, y, s=16, facecolor="white", edgecolor="0.45", lw=0.8, zorder=2)
        ax.scatter(new, y, s=16, color="#1f5a99", zorder=3)
        ax.set_xscale("log")
        ax.set_xlim(0.5, 9.0)
        ax.minorticks_off()
        ax.set_xticks([0.5, 1, 2, 4, 8], ["0.5", "1", "2", "4", "8"])
        ax.set_title(f"{SHORT[f]}\n{len(v['families'][f]['towns'])} towns", fontsize=8, loc="left")
        ax.set_ylim(len(stats) - 0.5, -0.5)
    axes[0].set_yticks(y, [LABEL[s] for s in stats])
    fig.supxlabel("distance to the held-out town ÷ spread between towns (1 = a typical town)", fontsize=8)
    handles = [Line2D([], [], marker="o", ls="", color="#1f5a99", ms=5, label=f"build {rev(v) or 'new'}")]
    if old is not None:
        handles.insert(0, Line2D([], [], marker="o", ls="", mfc="white", mec="0.45", ms=5, label=f"build {before_label or rev(old) or 'before'}"))
    fig.legend(handles=handles, loc="outside upper center", ncol=2, frameon=False, fontsize=8)
    fig.savefig(out, dpi=300)


if __name__ == "__main__":
    main(*sys.argv[1:5])
