#!/usr/bin/env python3
"""Held-out validation of the v2 street generator (atlas_fabric): leave one town out.

usage: fabric_validate.py FAB2_DIR WORK_DIR OUT_JSON [--seeds 11,12] [--terrain flat] [--jobs 8]
       [--population 100000] [--families compact,finegrain,...] [--bin PATH]

For every town h of every family: the family is calibrated without h (fabric_calibration.py
--exclude h), cities are generated from that table (metroflow-morph-city generate-with) and measured
with metroflow-morph-city fabric-city. For each statistic Rust reports, over the
towns of the family, the median of
  spread    D(h, B)   held-out town against the barycentre B of the other towns: how far a town lies
                      from a typical town of its family, the best a typical-town generator can do;
  generated D(G, h)   generated city G (mean over seeds) against the held-out town;
  fidelity  D(G, B)   generated city against the table it was generated from;
and the ratio generated / spread (1 for a generator that makes the typical town exactly). D is the
1-Wasserstein distance between quantile functions (of logarithms for positive scale quantities) or
the absolute difference of a scalar. Per band of r / R the same for block areas. Raw OSM extracts
are not read here; only the v2 fingerprints (aggregates) and generated cities.

Provenance: generated files are kept under WORK_DIR/<key>/. The cache key includes
the generator, the native measuring and reporting binaries, the input fingerprints,
the frontend sources, the terrain, the size and the population. Hashes isolate
independent runs, including runs from before the migration to native measurement.
Within a key, a calibration is reused only when it leaves out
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

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fabric_calibration as fc  # noqa: E402

WT = os.path.dirname(os.path.dirname(HERE))


def _request(op, **fields):
    """Send JSON to the native evaluator, without Python statistical fallbacks."""
    result = subprocess.run(
        [fc.native_bin("metroflow-fabric-report")],
        input=json.dumps({"op": op, **fields}, allow_nan=False).encode(),
        stdout=subprocess.PIPE, check=True,
    )
    return json.loads(result.stdout)


def w1(a, b, scale):
    return _request("w1", a=a, b=b, scale=scale)


def mean_q(rows):
    towns = [{"blocks": {"face_q": row}} for row in rows]
    return barycentre(towns)["blocks"]["face_q"]


def distances(x, y):
    return _request("distances", a=x, b=y)


def barycentre(towns):
    return _request("barycentre", towns=towns)


def run(cmd, log):
    """Translate the historical launch descriptions into native commands only."""
    if cmd[0] == sys.executable:
        if cmd[1] == os.path.join(HERE, "fabric_calibration.py"):
            cmd = [fc.native_bin(), "fabric-calibrate", *cmd[2:]]
        elif cmd[1] == os.path.join(HERE, "street_fabric_v2.py") and cmd[2] == "city":
            cmd = [fc.native_bin(), "fabric-city", *cmd[3:]]
        else:
            raise ValueError("unsupported launch description")
    env = os.environ.copy()
    # Parallel held-out towns should not each create a full machine-wide pool.
    env.setdefault("RAYON_NUM_THREADS", "1")
    with open(log, "a") as fh:
        return subprocess.run(cmd, stdout=fh, stderr=fh, env=env).returncode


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
            if os.path.exists(part):
                keep_aside(part)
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
    binary = os.path.abspath(opt.get("bin") or fc.native_bin())
    fabs, digest = {}, hashlib.sha256()
    for name in sorted(os.listdir(fab_dir)):
        if name.endswith(".json"):
            path = os.path.join(fab_dir, name)
            f = json.load(open(path))
            if f.get("schema") == "metroflow_street_fabric_v2" and fc.family_of(f["key"]):
                fabs[f["key"]] = f
                digest.update(name.encode() + bytes.fromhex(sha256_file(path)))
    scripts = {x: sha256_file(os.path.join(HERE, x)) for x in ("fabric_calibration.py", "fabric_validate.py")}
    native = {x: sha256_file(fc.native_bin(x)) for x in ("metroflow-morph-city", "metroflow-fabric-report")}
    provenance = {"git": git_state(), "binary": binary, "binary_sha256": sha256_file(binary),
                  "binary_mtime": datetime.datetime.fromtimestamp(os.path.getmtime(binary)).astimezone().isoformat(timespec="seconds"),
                  "fingerprints_sha256": digest.hexdigest(), "scripts_sha256": scripts, "python": platform.python_version(),
                  "native_sha256": native}
    key = hashlib.sha256(json.dumps([provenance["binary_sha256"], provenance["fingerprints_sha256"], scripts, native,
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
    report["families"] = _request(
        "report", families=families, towns={k: f["town"] for k, f in fabs.items()},
        generated=generated, runs=runs,
    )
    with open(target, "w") as fh:
        json.dump(report, fh, indent=1)
    for family, F in report["families"].items():
        print(family, len(F["towns"]), "towns; no city for", F["held_out_without_city"], "; failed steps", F["failed_steps"])
        for s, v in F["summary"].items():
            print(f"  {s:28s} spread {v['spread_median']:8.3f} generated {v['generated_median']:8.3f} fidelity {(v['fidelity_median'] if v['fidelity_median'] is not None else float('nan')):8.3f} ratio {v['ratio_generated_to_spread'] or float('nan'):5.2f}")


if __name__ == "__main__":
    main(sys.argv)
