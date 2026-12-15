#!/usr/bin/env python3
"""Check every Q11 number in the v1.5.1 docs against committed JSON records.

Usage: python3 tools/research/q11_check_release_docs.py [REPO_ROOT]
Reads only committed files; exits non-zero on the first mismatch.
"""
import json
import math
import sys
from pathlib import Path

FAMS = ("compact", "finegrain", "estates", "gridiron", "mixed")


def load(root, rel):
    return json.loads((root / rel).read_text(encoding="utf-8"))


def f3(x):
    return f"{x:.3f}"


def section(text, start, end=None):
    i = text.index(start)
    j = text.index(end, i) if end else len(text)
    return text[i:j]


def main(argv):
    root = Path(argv[1]).resolve() if len(argv) > 1 else Path(__file__).resolve().parents[2]
    split = load(root, "results/city_morphology_20261207/fabric_v2/density_gap_split_7a203fc2.json")
    rep1 = load(root, "results/city_morphology_20261207/fabric_v2/elongation_repair_18ff0987.json")
    rc = load(root, "results/q11_first_production_release_20261215/v22_attempt/receipt.json")
    v22 = load(root, "results/q11_first_production_release_20261215/v22_attempt/loto_218_prod.json")
    c08 = load(root, "results/q10_release_recovery/C08/2/loto.json")["loto_109x2_town_clustered"]
    table = load(root, "crates/metroflow-rust/data/fabric_calibration_prod_v2_1.json")
    morph = (root / "docs/research/CITY_MORPHOLOGY_20261207.md").read_text(encoding="utf-8")
    ssot = (root / "docs/qim/RESEARCH_SSOT_KO.md").read_text(encoding="utf-8")
    notes = (root / "docs/qim/q11_first_production_release_20261215/RELEASE_NOTES_v1.5.1_KO.md").read_text(
        encoding="utf-8")
    s1019 = section(morph, "### 10.19 ")
    q11 = section(ssot, "### Q11 ")
    checked = 0

    def need(doc, name, s):
        # Line wrapping in the Markdown source is not significant.
        nonlocal checked
        assert " ".join(s.split()) in " ".join(doc.split()), f"{name}: '{s}' not found"
        checked += 1

    # 1. Own-tile factor = tail x tile representation x mask weighting, exactly, on all towns.
    towns = split["towns"]["per_town"]
    assert len(towns) == 109
    err = max(abs(t["town_tail_over_q20"] * t["q20_over_tile_block_mean"] * t["tile_spatial_weighting"]
                  / t["own_mask_weighted_face_over_measured"] - 1) for t in towns)
    assert err < 1e-12, err
    assert f"{err:.1e}" == "3.3e-16", err
    need(s1019, "identity", "3.3e-16")
    need(q11, "identity", "3.3e-16")
    fam = split["towns"]["families"]
    for key in ("town_tail_over_q20", "q20_over_tile_block_mean", "tile_spatial_weighting",
                "own_mask_weighted_face_over_measured"):
        g = [fam[f][key + "_geometric_mean"] for f in FAMS]
        rng = f"{f3(min(g))}-{f3(max(g))}"
        need(s1019, key, rng)
        need(q11, key, rng.replace("-", "–"))
    face = {f: fam[f]["face_share_of_mask_geometric_mean"] for f in FAMS}
    assert min(face, key=face.get) == "estates" and max(face, key=face.get) == "gridiron"
    need(s1019, "face share estates", f"estates, {f3(face['estates'])}")
    need(s1019, "face share gridiron", f"gridiron, {f3(face['gridiron'])}")

    # 2. Repair 1 moved the 50% elongation level toward the towns in two families only.
    toward = []
    for f in FAMS:
        x = rep1["families"][f]
        a = x["by_build"]["7a203fc2"]["elong_50_median"]
        b = x["by_build"]["18ff0987"]["elong_50_median"]
        t = x["towns"]["median_50"]
        if abs(b - t) < abs(a - t):
            toward.append(f)
        need(s1019, f"repair1 {f}", f"{f3(a)} to {f3(b)}")
        need(s1019, f"repair1 town {f}", f3(t))
    assert toward == ["estates", "gridiron"], toward

    # 3. v2.1 cause: family factors, held-out block_face_m2 and paired area W1 CIs.
    fac = [table["families"][f]["effective_area_debias_factor"] for f in FAMS]
    assert math.isclose(min(fac), 1.94) and f3(max(fac)) == "2.592"
    need(s1019, "debias", "1.94 (gridiron) to\n   2.592 (estates)")
    need(q11, "debias", "1.94–2.592")
    obs = rc["not_gating_observations"]["block_face_m2_ratio_v20_v22_v21"]
    for f in FAMS:
        v20, v22v, v21 = obs[f]
        assert math.isclose(v20, v22["families"][f]["block_face_m2_ratio_v20"], abs_tol=5e-4)
        assert math.isclose(v22v, v22["families"][f]["block_face_m2_ratio_v21"], abs_tol=5e-4)
        need(s1019, f"block_face {f}", f"{f3(v20)} to {f3(v21)}")
    v21_bf = [obs[f][2] for f in FAMS]
    v20_bf = [obs[f][0] for f in FAMS]
    need(notes, "v21 block_face range", f"{f3(min(v21_bf))}–{f3(max(v21_bf))}")
    need(notes, "v20 block_face range", f"{f3(min(v20_bf))}–{f3(max(v20_bf))}")
    need(s1019, "v20 block_face range", f"{f3(min(v20_bf))}-{f3(max(v20_bf))}")
    est = c08["bound_estimands_by_family"]
    above = []
    for f in FAMS:
        e = est[f]["paired_area_w1_log_estimand"]
        lo, hi = e["ci95"]
        need(s1019, f"paired {f}", f"{f3(e['point_estimate'])} [{f3(lo)}, {f3(hi)}]")
        if lo > 1:
            above.append(f)
    assert above == ["compact", "finegrain", "mixed"], above
    dens21 = [est[f]["density_ratio_median_v21"] for f in FAMS]
    need(s1019, "v2.1 density", ", ".join(f3(x) for x in dens21[:4]) + " and " + f3(dens21[4]))
    need(notes, "v2.1 density range", f"{f3(min(dens21))}–{f3(max(dens21))}")
    need(q11, "v2.1 density range", f"{f3(min(dens21))}–{f3(max(dens21))}")
    dens20 = [v22["families"][f]["blocks_per_km2_ratio_median_v20"] for f in FAMS]
    need(s1019, "v2.0 density", f"{f3(min(dens20))}-{f3(max(dens20))}")
    need(notes, "v2.0 density", f"{f3(min(dens20))}–{f3(max(dens20))}")
    need(q11, "v2.0 density", f"{f3(min(dens20))}–{f3(max(dens20))}")

    # 4. v2.2 keep criteria.
    k = rc["criteria"]
    assert rc["status"] == "WITHDRAWN_FAILED_PREREGISTERED_CRITERIA"
    assert k["K1"]["pass"] is False and k["K1"]["built"] == 217 and k["K1"]["requested"] == 218
    assert "gb_harlow seed 12" in k["K1"]["refusal"]
    assert k["K2"]["pass"] is False
    for f, v in k["K2"]["density_median_by_family"].items():
        need(s1019, f"K2 {f}", f3(v))
        assert math.isclose(v, v22["families"][f]["blocks_per_km2_ratio_median_v21"], abs_tol=5e-4)
    need(notes, "K2 estates", "estates 1.403")
    need(notes, "K2 gridiron", "gridiron 1.325")
    assert all(k[x]["pass"] is True for x in ("K3", "K4", "K5", "K6")) and k["K7"]["pass"] is None
    need(s1019, "K5", f"geometric mean {f3(k['K5']['geometric_mean_60_v22'])} (v2.1 "
         f"{f3(k['K5']['geometric_mean_60_v21_committed'])}, v2.0 {f3(k['K5']['geometric_mean_60_v20'])})")
    need(q11, "K5", f"{f3(k['K5']['geometric_mean_60_v22'])}, v2.1 {f3(k['K5']['geometric_mean_60_v21_committed'])}")
    for f in FAMS:
        need(s1019, f"v22 block_face {f}", f3(obs[f][1]))
    elong = rc["not_gating_observations"]["block_elongation_ratio_v20_v22_v21"]["gridiron"][1]
    need(s1019, "v22 gridiron elongation", f"gridiron elongation {f3(elong)}")
    assert k["K6"]["built"] == 50

    # 5. Corrections after the independent review (section 10.19 item 8, SSOT Q11 correction).
    s8 = section(s1019, "8. **Corrections after the independent review")
    q11c = section(ssot, "**Q11 정정")
    rising = []
    for f in FAMS:
        e = rep1["families"][f]["paired_against_base"]["18ff0987"]["elong_50"]
        need(s8, f"paired {f}", f"{f3(e['median_ratio_change'])} ({e['pairs_lower']}/{e['pairs_higher']})")
        need(q11c, f"paired ko {f}", f3(e["median_ratio_change"]))
        if e["median_ratio_change"] > 1.01:
            rising.append(f)
    assert rising == ["gridiron"], rising
    cities = [rep1["families"]["mixed"]["by_build"][b]["cities"] for b in ("7a203fc2", "18ff0987")]
    need(s8, "mixed city sets", f"({cities[0]} and {cities[1]} cities)")
    need(s8, "debias range", f"{f3(min(fac)).rstrip('0')}-{f3(max(fac))}")
    need(notes, "unsigned ratio note", "부호 없는 거리 비")
    print(f"q11_check_release_docs OK: {checked} doc assertions against committed records")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
