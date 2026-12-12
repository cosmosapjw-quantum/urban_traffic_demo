#!/usr/bin/env python3
"""Held-out validation of the v2 street generator (atlas_fabric): leave one town out.

usage: fabric_validate.py FAB2_DIR WORK_DIR OUT_JSON [--seeds 11,12] [--terrain flat] [--jobs 8]
       [--population 100000] [--families compact,finegrain,...] [--bin PATH]

For every town h of every family: the family is calibrated without h (metroflow-morph-city fabric-calibrate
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
the terrain, the size and the population. Hashes isolate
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
a diagnostic. Detailed process logs are in log.txt. The design of the
generator was settled while looking at results on these same towns: the leave-one-town-out ratio
tests the calibration of a town it did not see, not the design.
"""
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fabric_calibration as fc  # noqa: E402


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
    return subprocess.check_output(
        [fc.native_bin("metroflow-fabric-report"), "sha256", path], text=True, stdin=subprocess.DEVNULL
    ).strip()


def one(job):
    """Relay the native fold's requested launches to legacy callback clients."""
    with subprocess.Popen(
        [fc.native_bin("metroflow-fabric-report"), "one"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
    ) as proc:
        try:
            print(json.dumps(job, default=os.fspath, allow_nan=False), file=proc.stdin, flush=True)
            for line in proc.stdout:
                message = json.loads(line)
                if "result" in message:
                    proc.stdin.close()
                    if proc.wait():
                        raise RuntimeError("native validation failed after result")
                    return tuple(message["result"])
                # Labels understood by historical callbacks. run() executes only Rust.
                prefix = {
                    "calibrate": [sys.executable, os.path.join(HERE, "fabric_calibration.py")],
                    "measure": [sys.executable, os.path.join(HERE, "street_fabric_v2.py"), "city"],
                    "generate": [job[7], "generate-with"],
                }[message["op"]]
                try:
                    rc = run([*prefix, *message["args"]], message["log"])
                except Exception:
                    # Return a failed child status before propagating the original I/O error.
                    print(-1, file=proc.stdin, flush=True)
                    for pending in proc.stdout:
                        if "result" in json.loads(pending):
                            break
                        print(-1, file=proc.stdin, flush=True)
                    raise
                print(rc, file=proc.stdin, flush=True)
            raise RuntimeError("native validation ended without a result")
        finally:
            proc.stdin.close()


def one_safe(job):
    """`one`, with an error inside the steps of a held-out town reported as its failed step."""
    try:
        return one(job)
    except Exception as e:  # noqa: BLE001 - recorded in the report, the other towns go on
        return job[3], [], None, {}, [{"step": "error", "returncode": None, "log_tail": [f"{type(e).__name__}: {e}"]}]


def main(argv):
    subprocess.run(
        [fc.native_bin("metroflow-fabric-report"), "validate", *argv[1:], "--morph", fc.native_bin()],
        check=True, stdin=subprocess.DEVNULL,
    )
    with open(argv[3]) as fh:
        report = json.load(fh)
    for family, F in report["families"].items():
        print(family, len(F["towns"]), "towns; no city for", F["held_out_without_city"], "; failed steps", F["failed_steps"])
        for s, v in F["summary"].items():
            print(f"  {s:28s} spread {v['spread_median']:8.3f} generated {v['generated_median']:8.3f} fidelity {(v['fidelity_median'] if v['fidelity_median'] is not None else float('nan')):8.3f} ratio {(v['ratio_generated_to_spread'] if v['ratio_generated_to_spread'] is not None else float('nan')):5.2f}")


if __name__ == "__main__":
    main(sys.argv)
