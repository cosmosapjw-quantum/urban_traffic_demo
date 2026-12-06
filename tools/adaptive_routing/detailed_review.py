"""Build and verify an expanded recorded city review, preserving the original evidence."""
import argparse
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
from city_review import checked, encode, gzip_copy, load, sha


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run_root", type=Path)
    parser.add_argument("controller", type=Path)
    parser.add_argument("class_root", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("delivery", type=Path)
    args = parser.parse_args()
    root, class_root = args.run_root.resolve(), args.class_root.resolve()
    repo = Path(__file__).resolve().parents[2]
    ctl, work, delivery = args.controller.resolve(strict=True), args.work.resolve(), args.delivery.resolve()
    if delivery.exists():
        raise FileExistsError(delivery)
    work.mkdir(parents=True, exist_ok=False)
    city = root / "inputs/base_city.json"
    stock = {}
    sources = {}
    for key, code in [("baseline", "H0"), ("detour", "H1")]:
        run = root / "city" / f"A11_M_{code}_B2_PS7_DT5"
        manifest = root / "inputs" / key / "manifest.json"
        entries = [city, manifest, run / "day.json", run / "stdout"]
        receipt = load(run / "verified.json")
        if not receipt["pass_scoped"] or receipt["day_sha256"] != sha(entries[2]):
            raise ValueError(f"native source receipt differs: {key}")
        stock[key] = class_root / (key + ".json")
        label = "Base road network" if code == "H0" else "Network with added detour"
        argv = [ctl, "qim-review"]
        for entry in entries:
            argv.extend([entry, sha(entry)])
        checked([*argv, work / key, label], stdout=subprocess.DEVNULL)
        sources[key] = {name: sha(p) for name, p in zip(
            ["city", "manifest", "day", "stream", "class_stock", "spatial_projection"],
            [*entries, stock[key], work / key / "spatial.json"], strict=True)}
    html = work / "metroflow_detailed_review.html"
    with html.open("xb") as out:
        checked([sys.executable, "-m", "metroflow_frontend", work / "baseline/spatial.json",
                 "--html", "--compare", work / "detour/spatial.json", "--city", city,
                 "--class-stock", stock["baseline"], "--compare-class-stock", stock["detour"]],
                env={**os.environ, "PYTHONPATH": str(repo / "frontend/src")}, stdout=out)
    capture = work / "browser"
    checked(["node", repo / "tools/adaptive_routing/capture_detailed.cjs", html, capture, "1920", "1080"])
    movie = work / "metroflow_detailed_review.mp4"
    media = encode(capture, movie)
    checked([sys.executable, repo / "tools/adaptive_routing/verify_detailed_video.py", movie, capture, work / "decode"])
    delivery.mkdir(parents=True)
    shutil.copy2(movie, delivery / movie.name)
    shutil.copy2(html, delivery / html.name)
    for name in ["overview.png", "congestion.png", "first.png", "last.png", "detail_zoom.png", "browser_validation.json"]:
        shutil.copy2(capture / name, delivery / name)
    shutil.copy2(work / "decode/decode_receipt.json", delivery / "decode_receipt.json")
    for key in ("baseline", "detour"):
        gzip_copy(stock[key], delivery / (key + "_class_stock.json.gz"))
    browser = load(capture / "browser_validation.json")
    media.update({
        "scope": "Native matched same-demand city observations with exact per-class stock replays",
        "sources": sources, "controller_sha256": sha(ctl),
        "observed_sample_times_s": [x["time_s"] for x in browser["checks"]],
        "physical_road_step_s": 5, "observed_sample_interval_s": 1800,
        "browser_exceptions": browser["runtime_exceptions"],
        "class_replay_verified": True,
        "geometry": "native city blocks, water, protected reserve and polylines. Only added directed connector is schematic.",
        "direction": "both directions, cartographic offsets",
        "vehicle_symbols": "one marker per link holding that class; no individual locations or speed inferred",
        "artifacts": {p.name: {"bytes": p.stat().st_size, "sha256": sha(p)} for p in sorted(delivery.iterdir())},
    })
    (delivery / "review_manifest.json").write_text(json.dumps(media, indent=2)+"\n")


if __name__ == "__main__":
    main()
