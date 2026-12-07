#!/usr/bin/env python3
"""Held-out validation of the v2 street generator (atlas_fabric): leave one town out.

usage: fabric_validate.py FAB2_DIR WORK_DIR OUT_JSON [--seeds 11,12] [--terrain flat] [--jobs 8]
       [--population 100000] [--families compact,finegrain,...] [--bin PATH]

For every town h of every family: the family is calibrated without h (fabric_calibration.py
--exclude h), cities are generated from that table (metroflow-morph-city generate-with) and measured
like the mapped towns (street_fabric_v2.py city). For each statistic the script reports, over the
towns of the family, the median of
  spread    D(h, B)   held-out town against the barycentre B of the other towns: how far a town lies
                      from a typical town of its family, the best a typical-town generator can do;
  generated D(G, h)   generated city G (mean over seeds) against the held-out town;
  fidelity  D(G, B)   generated city against the table it was generated from;
and the ratio generated / spread (1 for a generator that makes the typical town exactly). D is the
1-Wasserstein distance between quantile functions (of logarithms for positive scale quantities) or
the absolute difference of a scalar. Per band of r / R the same for block areas. Raw OSM extracts
are not read here; only the v2 fingerprints (aggregates) and generated cities.

Provenance: generated files are kept under WORK_DIR/<key>/, where the key hashes the generator
binary, the fingerprints, the measuring scripts and the modules they import, the numpy and scipy
versions, the terrain, the size and the population, so a rerun never takes outputs of another
generator or request for its own. Within a key, a calibration is reused only when it leaves out
the held-out town; a city only when its receipt names the requested style, terrain, size, seed,
population and table and the city's own identity; a measurement only when it is readable and names
the identity of the city beside it. A receipt or measurement without its city, and a measurement
that is unreadable or of another city, is renamed to *.orphan (nothing is deleted) and made again;
measurements are written to a temporary file and renamed when complete. A calibration or city that
fails these checks is reported as a failed step and left as it is, and an error inside the steps of
one held-out town is reported as a failed step of that town. The report records the git revision,
those hashes, the table hash and the identities of every held-out run, and every failed step with
the end of its log. The design of the
generator was settled while looking at results on these same towns: the leave-one-town-out ratio
tests the calibration of a town it did not see, not the design.
"""
import datetime
import hashlib
import json
import os
import platform
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import scipy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fabric_calibration as fc  # noqa: E402

WT = os.path.dirname(os.path.dirname(HERE))
BIN = os.path.join(WT, "target", "release", "metroflow-morph-city")
# (name, getter, scale): scale "log" compares logarithms of a positive quantity, "lin" the values
QUANTILES = [
    ("block_face_m2", lambda t: t["blocks"]["face_q"], "log"),
    ("block_elongation", lambda t: t["blocks"]["face_elong_q"], "log"),
    ("segment_length_m", lambda t: t["segments"]["length_q"], "log"),
    ("dead_end_length_m", lambda t: t["segments"]["dead_end_length_q"], "log"),
    ("main_cell_face_ha", lambda t: t.get("main_cells", {}).get("face_ha_q"), "log"),
    ("stem_off_perpendicular_deg", lambda t: t["junction"]["stem_off_perpendicular_q"], "lin"),
    ("through_deflection_deg", lambda t: t["junction"]["through_deflection_q"], "lin"),
]
SCALARS = [
    ("dead_end_share", lambda t: t["degree"]["dead_end_share"]),
    ("four_way_share", lambda t: t["degree"]["four_way_share"]),
    ("junctions_per_km2", lambda t: t["degree"]["junctions_per_km2"]),
    ("street_km_per_km2", lambda t: t["segments"]["street_km_per_km2"]),
    ("psi4", lambda t: t["orientation"]["psi4"]),
]


def w1(a, b, scale):
    if not a or not b:
        return None
    a, b = np.asarray(a, float), np.asarray(b, float)
    if len(a) != len(b):
        k = min(len(a), len(b))
        lv = (np.arange(k) + 0.5) / k
        a = np.interp(lv, (np.arange(len(a)) + 0.5) / len(a), a)
        b = np.interp(lv, (np.arange(len(b)) + 0.5) / len(b), b)
    if scale == "log":
        if (a <= 0).any() or (b <= 0).any():
            return None
        a, b = np.log(a), np.log(b)
    return float(np.mean(np.abs(a - b)))


def mean_q(rows):
    rows = [r for r in rows if r]
    if not rows:
        return None
    k = min(len(r) for r in rows)
    return [float(x) for x in np.mean([r[:k] for r in rows], axis=0)]


def distances(x, y):
    """Distances between two fingerprints (town dicts), statistic by statistic."""
    out = {}
    for name, get, scale in QUANTILES:
        try:
            out[name] = w1(get(x), get(y), scale)
        except (KeyError, TypeError):
            out[name] = None
    for name, get in SCALARS:
        try:
            a, b = get(x), get(y)
            out[name] = abs(a - b) if a is not None and b is not None and np.isfinite(a) and np.isfinite(b) else None
        except KeyError:
            out[name] = None
    for b in range(3):
        try:
            out[f"block_face_m2_band{b}"] = w1(x["blocks_by_band"][b]["face_q"], y["blocks_by_band"][b]["face_q"], "log")
        except (KeyError, IndexError, TypeError):
            out[f"block_face_m2_band{b}"] = None
    return out


def barycentre(towns):
    """Typical town of a list of fingerprints: quantile functions averaged level by level."""
    out = {"blocks": {}, "segments": {}, "junction": {}, "degree": {}, "orientation": {}, "main_cells": {}, "blocks_by_band": [{}, {}, {}]}
    out["blocks"]["face_q"] = mean_q([t["blocks"]["face_q"] for t in towns])
    out["blocks"]["face_elong_q"] = mean_q([t["blocks"]["face_elong_q"] for t in towns])
    out["segments"]["length_q"] = mean_q([t["segments"]["length_q"] for t in towns])
    out["segments"]["dead_end_length_q"] = mean_q([t["segments"]["dead_end_length_q"] for t in towns])
    out["main_cells"]["face_ha_q"] = mean_q([t.get("main_cells", {}).get("face_ha_q") for t in towns])
    out["junction"]["stem_off_perpendicular_q"] = mean_q([t["junction"]["stem_off_perpendicular_q"] for t in towns])
    out["junction"]["through_deflection_q"] = mean_q([t["junction"]["through_deflection_q"] for t in towns])
    for name, get in SCALARS:
        vals = [get(t) for t in towns]
        vals = [v for v in vals if v is not None and np.isfinite(v)]
        key = {"dead_end_share": "degree", "four_way_share": "degree", "junctions_per_km2": "degree", "street_km_per_km2": "segments", "psi4": "orientation"}[name]
        out[key][{"psi4": "psi4"}.get(name, name)] = float(np.mean(vals)) if vals else None
    for b in range(3):
        out["blocks_by_band"][b]["face_q"] = mean_q([t["blocks_by_band"][b].get("face_q") for t in towns if len(t.get("blocks_by_band", [])) > b])
    return out


def run(cmd, log):
    with open(log, "a") as fh:
        return subprocess.run(cmd, stdout=fh, stderr=fh).returncode


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tail(path, n=12):
    try:
        with open(path, errors="replace") as fh:
            return fh.read().splitlines()[-n:]
    except OSError:
        return []


def git_state():
    """HEAD when the validation runs (not necessarily the binary's source: compare its commit time
    with the binary's modification time; the binary hash is the identity)."""
    rev = subprocess.run(["git", "-C", WT, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    when = subprocess.run(["git", "-C", WT, "log", "-1", "--format=%cI"], capture_output=True, text=True).stdout.strip()
    dirty = subprocess.run(["git", "-C", WT, "status", "--porcelain", "--untracked-files=no"], capture_output=True, text=True).stdout.strip()
    return {"revision": rev, "commit_time": when, "uncommitted_changes_to_tracked_files": bool(dirty)}


def keep_aside(path):
    """Rename a file that is not reused to <path>.orphan (or .orphan1, ...): nothing is deleted."""
    k, dest = 0, path + ".orphan"
    while os.path.exists(dest):
        k += 1
        dest = f"{path}.orphan{k}"
    os.rename(path, dest)


def measures(fab, city):
    """Whether the measurement `fab` is readable and is of the city `city`."""
    try:
        m = json.load(open(fab))
        return "town" in m and m.get("identity") is not None and m.get("identity") == json.load(open(city)).get("identity")
    except (OSError, ValueError):
        return False


def stale(rec, family, terrain, seed, population, table_sha, city):
    """Why an existing city and its receipt do not answer the request (None when they do)."""
    try:
        r = json.load(open(rec))
    except (OSError, ValueError) as e:
        return f"unreadable receipt: {e}"
    want = {"style": f"fabric-{family}", "terrain": terrain, "size_m": 12000.0, "seed": seed, "population": population}
    for k, v in want.items():
        if r.get(k) != v:
            return f"receipt {k} {r.get(k)!r} is not {v!r}"
    if r.get("calibration", {}).get("sha256") != table_sha:
        return "receipt table hash differs from the table"
    try:
        ident = json.load(open(city)).get("identity")
    except (OSError, ValueError) as e:
        return f"unreadable city: {e}"
    if not ident or r.get("identity") != ident:
        return "receipt identity differs from the city's"
    return None


def one(job):
    """Calibrate without the held-out town, generate the seeds, measure them. Returns the held-out
    town, its measured cities, the table hash, the city identities and the failed steps."""
    fab_dir, work, family, held, seeds, terrain, population, binary = job
    d = os.path.join(work, held)
    os.makedirs(d, exist_ok=True)
    cal = os.path.join(d, "calibration.json")
    log = os.path.join(d, "log.txt")
    failures = []
    if os.path.exists(cal):
        try:
            left_out = json.load(open(cal)).get("excluded")
        except (OSError, ValueError) as e:
            left_out = f"unreadable: {e}"
        if left_out != [held]:
            failures.append({"step": "reuse", "returncode": None, "log_tail": [f"calibration leaves out {left_out!r}, not [{held!r}]"]})
            return held, [], None, {}, failures
    else:
        rc = run([sys.executable, os.path.join(HERE, "fabric_calibration.py"), fab_dir, cal, "--exclude", held], log)
        if rc != 0 or not os.path.exists(cal):
            failures.append({"step": "calibrate", "returncode": rc, "log_tail": tail(log)})
            return held, [], None, {}, failures
    made, identities = [], {}
    table_sha = sha256_file(cal)
    for seed in seeds:
        city, rec, fab = (os.path.join(d, f"{x}_{seed}.json") for x in ("city", "receipt", "fab"))
        fresh = not os.path.exists(city)
        if fresh:
            # a receipt or measurement left without its city is kept aside and made again with it
            for x in (rec, fab):
                if os.path.exists(x):
                    keep_aside(x)
            rc = run([binary, "generate-with", cal, f"fabric-{family}", terrain, "12000", str(seed), str(population), city, rec], log)
            if rc != 0 or not os.path.exists(city):
                failures.append({"step": "generate", "seed": seed, "returncode": rc, "log_tail": tail(log)})
                continue
        else:
            why = stale(rec, family, terrain, seed, population, table_sha, city)
            if why:
                failures.append({"step": "reuse", "seed": seed, "returncode": None, "log_tail": [why]})
                continue
            # a measurement is kept only when it is readable and of this city
            if os.path.exists(fab) and not measures(fab, city):
                keep_aside(fab)
        if fresh or not os.path.exists(fab):
            part = fab + ".part"
            rc = run([sys.executable, os.path.join(HERE, "street_fabric_v2.py"), "city", city, part], log)
            if rc != 0 or not measures(part, city):
                failures.append({"step": "measure", "seed": seed, "returncode": rc, "log_tail": tail(log)})
                continue
            os.replace(part, fab)
        identities[str(seed)] = json.load(open(city)).get("identity")
        made.append(json.load(open(fab))["town"])
    return held, made, table_sha, identities, failures


def one_safe(job):
    """`one`, with an error inside the steps of a held-out town reported as its failed step."""
    try:
        return one(job)
    except Exception as e:  # noqa: BLE001 - recorded in the report, the other towns go on
        return job[3], [], None, {}, [{"step": "error", "returncode": None, "log_tail": [f"{type(e).__name__}: {e}"]}]


def main(argv):
    fab_dir, work, target = argv[1:4]
    opt = {a[2:]: argv[i + 1] for i, a in enumerate(argv) if a.startswith("--")}
    seeds = [int(x) for x in opt.get("seeds", "11,12").split(",")]
    terrain, jobs, population = opt.get("terrain", "flat"), int(opt.get("jobs", "8")), int(opt.get("population", "100000"))
    binary = os.path.abspath(opt.get("bin", BIN))
    fabs, digest = {}, hashlib.sha256()
    for name in sorted(os.listdir(fab_dir)):
        if name.endswith(".json"):
            path = os.path.join(fab_dir, name)
            f = json.load(open(path))
            if f.get("schema") == "metroflow_street_fabric_v2" and fc.family_of(f["key"]):
                fabs[f["key"]] = f
                digest.update(name.encode() + bytes.fromhex(sha256_file(path)))
    scripts = {x: sha256_file(os.path.join(HERE, x)) for x in ("fabric_calibration.py", "street_fabric_v2.py", "street_fabric.py")}
    provenance = {"git": git_state(), "binary": binary, "binary_sha256": sha256_file(binary),
                  "binary_mtime": datetime.datetime.fromtimestamp(os.path.getmtime(binary)).astimezone().isoformat(timespec="seconds"),
                  "fingerprints_sha256": digest.hexdigest(), "scripts_sha256": scripts, "python": platform.python_version(),
                  "numpy": np.__version__, "scipy": scipy.__version__}
    key = hashlib.sha256(json.dumps([provenance["binary_sha256"], provenance["fingerprints_sha256"], scripts, np.__version__, scipy.__version__,
                                     terrain, population, 12000], sort_keys=True).encode()).hexdigest()[:16]
    provenance["cache_key"] = key
    families = opt.get("families", ",".join(fc.FAMILIES)).split(",")
    work = os.path.join(work, key)
    todo = [(fab_dir, work, fc.family_of(k), k, seeds, terrain, population, binary) for k in sorted(fabs) if fc.family_of(k) in families]
    os.makedirs(work, exist_ok=True)
    with ThreadPoolExecutor(jobs) as pool:
        results = list(pool.map(one_safe, todo))
    generated = {r[0]: r[1] for r in results}
    runs = {r[0]: {"table_sha256": r[2], "identities": r[3], "failures": r[4]} for r in results}
    report = {"schema": "metroflow_fabric_validation_v1", "seeds": seeds, "terrain": terrain, "population": population,
              "distance": "1-Wasserstein between quantile functions (of logarithms for positive scale quantities); absolute difference for scalars",
              "provenance": provenance,
              "note": "the design of the generator was settled while looking at results on these same towns; the ratio tests the calibration of an unseen town, not the design",
              "families": {}}
    for family in families:
        keys = [k for k in sorted(fabs) if fc.family_of(k) == family]
        rows = {}
        for h in keys:
            rest = [fabs[k]["town"] for k in keys if k != h]
            bary = barycentre(rest)
            town = fabs[h]["town"]
            g = generated.get(h, [])
            per = {"spread": distances(town, bary), "generated": [], "fidelity": [], "run": runs.get(h)}
            for city in g:
                per["generated"].append(distances(city, town))
                per["fidelity"].append(distances(city, bary))
            rows[h] = per
        summary = {}
        stats = list(next(iter(rows.values()))["spread"].keys()) if rows else []
        for s in stats:
            sp = [r["spread"][s] for r in rows.values() if r["spread"][s] is not None]
            ge = [float(np.mean(v)) for r in rows.values() for v in [[x[s] for x in r["generated"] if x[s] is not None]] if v]
            fi = [float(np.mean(v)) for r in rows.values() for v in [[x[s] for x in r["fidelity"] if x[s] is not None]] if v]
            if not sp or not ge:
                continue
            summary[s] = {"spread_median": float(np.median(sp)), "generated_median": float(np.median(ge)), "fidelity_median": float(np.median(fi)),
                          "ratio_generated_to_spread": float(np.median(ge) / np.median(sp)) if np.median(sp) > 0 else None,
                          "towns": len(sp), "towns_generated": len(ge)}
        failed = [h for h in keys if not generated.get(h)]
        report["families"][family] = {"towns": keys, "held_out_without_city": failed,
                                      "failed_steps": sum(len(runs[h]["failures"]) for h in keys if h in runs),
                                      "summary": summary, "per_town": rows}
    with open(target, "w") as fh:
        json.dump(report, fh, indent=1)
    for family, F in report["families"].items():
        print(family, len(F["towns"]), "towns; no city for", F["held_out_without_city"], "; failed steps", F["failed_steps"])
        for s, v in F["summary"].items():
            print(f"  {s:28s} spread {v['spread_median']:8.3f} generated {v['generated_median']:8.3f} fidelity {v['fidelity_median']:8.3f} ratio {v['ratio_generated_to_spread'] or float('nan'):5.2f}")


if __name__ == "__main__":
    main(sys.argv)
