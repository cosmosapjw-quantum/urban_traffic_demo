#!/usr/bin/env python3
"""Calibration table of the v2 generator (atlas_fabric) from the v2 street-fabric fingerprints.

usage: fabric_calibration.py FAB2_DIR OUT_JSON [--exclude KEY ...] [--summary]

A town belongs to the family of its country code (the town key prefix), as in fabric_envelope.py:
  compact kr es uy, finegrain jp np tn, estates gb, gridiron us, mixed de nl ee lu fr.
For every family the table holds
  * barycentres: the mean, level by level, of the towns' quantile functions (the 1-D Wasserstein
    barycentre: a typical town of the family, not the pooled mixture of its blocks);
  * means of the towns' scalar statistics and the per-town values they come from;
  * the pool of 1 km tiles of the family's towns, by equal-area band of the nominal disc;
  * land use of all towns, blocks without mapped land use counted as residential (as in
    street_fabric_v2.py), with the mean share of mapped block area beside it.
--exclude drops towns (a held-out fold). Every number is an aggregate of OpenStreetMap data.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

FAMILIES = {"compact": ("kr", "es", "uy"), "finegrain": ("jp", "np", "tn"), "estates": ("gb",), "gridiron": ("us",),
            "mixed": ("de", "nl", "ee", "lu", "fr")}
USES = ("farm", "forest", "residential", "commercial", "industrial", "civic", "open", "water")


def family_of(key):
    for name, codes in FAMILIES.items():
        if key.split("_")[0] in codes:
            return name
    return None


def native_bin(name="metroflow-morph-city"):
    """Resolve explicit paths first, then installed or repository-native builds."""
    override = os.environ.get(name.upper().replace("-", "_"))
    if override:
        return shutil.which(override) or override
    directory = os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    if directory:
        return str((Path(directory).expanduser() / name).resolve())
    installed = shutil.which(name)
    if installed:
        return installed
    root = Path(__file__).resolve().parents[2] / "target"
    for profile in ("release", "debug"):
        candidate = root / profile / name
        if candidate.is_file():
            return str(candidate)
    raise FileNotFoundError(f"Build {name} or set METROFLOW_NATIVE_BIN_DIR")


def _write_table(src, target, exclude):
    # The native command creates new files exclusively. Publish on success so a
    # repeat invocation keeps the previous complete output on failure.
    target = Path(target)
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        out = Path(tmp) / "calibration.json"
        subprocess.run([native_bin(), "fabric-calibrate", src, out, "--exclude", *exclude],
                       stdout=subprocess.DEVNULL, check=True)
        os.replace(out, target)


def calibrate(fabs):
    """Compatibility API for in-memory JSON fingerprints."""
    with tempfile.TemporaryDirectory() as tmp:
        for i, record in enumerate(fabs.values()):
            with (Path(tmp) / f"{i}.json").open("w") as stream:
                json.dump(record, stream, allow_nan=False)
        out = Path(tmp) / "calibration.json"
        _write_table(tmp, out, [])
        cal = json.loads(out.read_bytes())
        cal.pop("excluded", None)
        return cal


def main(argv):
    src, target = argv[1:3]
    exclude = []
    if "--exclude" in argv:
        exclude = [x for x in argv[argv.index("--exclude") + 1:] if not x.startswith("--")]
    _write_table(src, target, exclude)
    if "--summary" in argv:
        cal = json.loads(Path(target).read_bytes())
        for fam, F in cal["families"].items():
            print(fam, len(F["towns"]), "towns;", "landuse", len(F["landuse_towns"]), "(pooled)" if F["landuse_pooled"] else "",
                  "density", F["density_per_km2"], "arterials@R", F["arterial_crossings_R"], "tiles", [len(x) for x in F["tiles_by_band"]],
                  "face p50", F["face_q"][len(F["face_q"]) // 2] if F["face_q"] else None, "align", F["axis_alignment"])


if __name__ == "__main__":
    main(sys.argv)
