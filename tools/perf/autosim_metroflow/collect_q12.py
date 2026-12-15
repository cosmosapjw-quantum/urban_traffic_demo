#!/usr/bin/env python3
"""Copy the Q12 evidence into results/q12_perf_gpu_20261215 (small JSON only).

usage: collect_q12.py RAW_Q12_DIR REPO
QIM lanes written before `day_content_sha256` existed are re-hashed from their day files.
"""
import json
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from adapter import day_content_sha256  # noqa: E402


def main(raw, repo):
    raw, out = Path(raw), Path(repo) / "results/q12_perf_gpu_20261215"
    out.mkdir(parents=True, exist_ok=True)
    shutil.copy2(raw / "autosim_native/native_report.json", out / "autosim_native_report.json")
    shutil.copy2(raw / "logs/mh_edt_bound.json", out / "mathharness_edt_i64_bound.json")
    shutil.copy2(raw / "logs/etg_generate.out", out / "etg_generate_summary.json")
    for name in ("lane_fabric_edt2", "lane_fabric_gpu", "lane_qim_28800", "lane_qim_86400"):
        src = raw / name / "lane_report.json"
        if not src.exists():
            continue
        rep = json.loads(src.read_text())
        if rep["kind"] == "qim":
            for r in rep["rows"]:
                d = raw / name / f"{Path(r['item']).stem}.{r['slot']}{r['arm']}" / "out.json"
                r["out_sha256"] = day_content_sha256(json.loads(d.read_text()))
            for item, s in rep["summary"].items():
                s["identical"] = len({r["out_sha256"] for r in rep["rows"] if r["item"] == item}) == 1
            rep["all_identical"] = all(s["identical"] for s in rep["summary"].values())
            rep["identity_note"] = "out_sha256 = day_content_sha256 (wall times, peak RSS and executable hash excluded)"
        (out / f"{name.replace('_edt2', '_edt')}.json").write_text(json.dumps(rep, indent=1) + "\n")
    print(sorted(p.name for p in out.iterdir()))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
