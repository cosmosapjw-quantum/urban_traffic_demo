#!/usr/bin/env python3
"""Figure of the held-out validation of the v2 generator (from fabric_validate.py output).

usage: fabric_validation_figure.py VALIDATION_JSON OUT_PNG
Each dot: median over held-out towns of D(generated city, held-out town) divided by the median of
D(held-out town, barycentre of the other towns), per statistic and family (1 = as close as a
typical town of the family).
"""
import json
import sys

import numpy as np
import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402

FAMS = ["compact", "finegrain", "estates", "gridiron", "mixed"]
NAMES = {"compact": "compact (KR, ES, UY)", "finegrain": "fine-grain (JP, NP, TN)", "estates": "estates (GB)",
         "gridiron": "gridiron (US)", "mixed": "mixed (DE, NL, EE, LU, FR)"}
LABEL = {"block_face_m2": "block area", "block_elongation": "block elongation", "main_cell_face_ha": "main-road cell area",
         "through_deflection_deg": "through-street deflection", "four_way_share": "four-way share", "psi4": "grid order ψ4",
         "dead_end_share": "dead-end share", "segment_length_m": "segment length", "street_km_per_km2": "street km per km²",
         "dead_end_length_m": "dead-end length", "stem_off_perpendicular_deg": "stem angle off 90°", "junctions_per_km2": "junctions per km²"}


def main(src, out):
    v = json.load(open(src))
    ratio = {f: {s: v["families"][f]["summary"][s]["ratio_generated_to_spread"] for s in LABEL} for f in FAMS}
    towns = {f: len(v["families"][f]["towns"]) for f in FAMS}
    stats = sorted(LABEL, key=lambda s: np.median([ratio[f][s] for f in FAMS]))
    plt.rcParams.update({"font.size": 8, "axes.spines.top": False, "axes.spines.right": False})
    fig, ax = plt.subplots(figsize=(7.2, 4.6), layout="constrained")
    ax.axvspan(0.5, 1.0, color="#eef3f2", zorder=0)
    ax.axvline(1.0, color="#52666c", lw=0.8, zorder=1)
    for k, (f, c, m) in enumerate(zip(FAMS, ["#0072B2", "#E69F00", "#009E73", "#CC79A7", "#D55E00"], "os^Dv")):
        y = np.arange(len(stats)) + (k - 2) * 0.14
        ax.scatter([ratio[f][s] for s in stats], y, s=18, color=c, marker=m, zorder=3, linewidths=0, label=f"{NAMES[f][:-1]}; {towns[f]})")
    ax.set_yticks(range(len(stats)), [LABEL[s] for s in stats])
    ax.set_ylim(len(stats) - 0.4, -0.6)
    ax.set_xscale("log")
    ax.set_xlim(0.5, 9)
    ax.minorticks_off()
    ax.set_xticks([0.5, 1, 2, 4, 8], ["0.5", "1", "2", "4", "8"])
    ax.set_xlabel("distance to held-out town ÷ distance between real towns (1 = a typical town of the family)")
    ax.set_title("Generated cities against towns left out of the calibration", loc="left")
    ax.legend(loc="upper center", bbox_to_anchor=(0.42, -0.16), ncol=3, frameon=False, fontsize=7, handletextpad=0.3, columnspacing=1.2)
    fig.savefig(out, dpi=200)


if __name__ == "__main__":
    main(*sys.argv[1:3])
