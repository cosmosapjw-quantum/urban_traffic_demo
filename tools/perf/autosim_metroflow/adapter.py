#!/usr/bin/env python3
"""MetroFlow adapter for the local AutoSim installation (Q12). No auto-promotion.

native OUT        stage the QIM point-queue problem, run AutoSim 0.1.2 natively (Numerical
                  mode, three registered schemes) under the Foundry's network-less
                  bubblewrap, read its KB read-only, and judge every scheme independently
                  against exact rationals on unseen cases.
lane KIND A B OUT [ITEMS...]
                  evaluate two MetroFlow binary directories (A = reference, B = candidate)
                  in a network-less bubblewrap: KIND fabric runs `metroflow-morph-city
                  fabric-city` on each city file, KIND qim runs the coarse C05 benchmark to
                  a horizon; outputs must be byte-identical, timing is AB-BA-AB.
The shared Foundry install is read-only; nothing here modifies it.
"""
import hashlib
import json
import math
import os
import shutil
import sqlite3
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FOUNDRY = Path.home() / ".local/share/cosmo-autosim/foundry/harness/autosim"
sys.path.insert(0, str(HERE))
import law  # noqa: E402

DATASET = "mfq"
HORIZON = 480
ORDER = "ABBAAB"
# (a, c, tau, p, split): dyadic rates per 1.25 s step; c = 0.625 is one 1,800 veh/h lane.
CASES = [(0.75, 0.625, 24, 240, "train"), (1.0, 0.625, 8, 120, "train"), (0.5, 0.375, 40, 300, "train"),
         (0.875, 0.5, 16, 200, "train"), (1.0, 0.375, 32, 360, "val"), (0.625, 0.5, 12, 400, "val"),
         (0.375, 0.25, 64, 180, "val"), (1.25, 0.625, 48, 320, "test"), (0.25, 0.625, 20, 240, "test")]
# Independent judge cases: never given to AutoSim (longer horizon, empty demand, no queue).
JUDGE = [(1.5, 1.25, 96, 600, 960), (0.0, 0.625, 10, 100, 700), (0.5, 0.875, 5, 900, 960),
         (2.0, 0.125, 0, 50, 800), (0.75, 0.75, 33, 333, 900)]


def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def foundry():
    sys.path.insert(0, str(FOUNDRY))
    import isolation  # the Foundry's pinned runtime check and outer bubblewrap
    return isolation


def stage(job, rows):
    iso = foundry()
    import numpy as np
    job.mkdir(parents=True)
    proof = iso.probe(job)
    raw = job / "input"
    raw.mkdir()
    dep = [[float(x) for x in law.truth(a, c, tau, p, HORIZON)] for a, c, tau, p, _ in CASES]
    arrays = {"departures": np.array(dep), "split": np.array([s for *_, s in CASES])}
    for k, name in enumerate(law.SCALARS):
        arrays[name] = np.array([float(row[k]) if k < 4 else 0.0 for row in CASES])
    np.savez(raw / "data.npz", **arrays)
    draft = {"schema": "autosim-problem/1", "id": DATASET,
             "fields": {"departures": {"unit": "veh", "description": "cumulative departures of a QIM point-queue bottleneck"}},
             "scalars": {n: {"unit": u} for n, u in zip(law.SCALARS, ("veh/step", "veh/step", "step", "step", "step"))},
             "dt": 1.0, "description": "MetroFlow QIM point queue: delayed pulse arrivals, constant service, empty start.",
             "windows": {"input": 1, "horizon": HORIZON, "perTrajectory": "first"},
             "split": {"rule": "column", "key": "split"}}
    (raw / "draft.json").write_text(json.dumps(draft))
    iso.run(job, ["autosim", "problem", "new", "--data", "input/data.npz", "--draft", "input/draft.json", "--out", "app"], "scaffold")
    shutil.rmtree(raw)
    eng = job / "adapter"
    eng.mkdir()
    shutil.copy2(HERE / "agent.py", eng / "agent")
    (eng / "agent").chmod(0o755)
    programs = [{"program": law.program(law.check_proposal(r)), "label": json.dumps(r, sort_keys=True)} for r in rows]
    (eng / "programs.json").write_text(json.dumps(programs))
    proof.update(data_sha256=sha(job / f"app/data/{DATASET}/trajectories.npz"), agent_sha256=sha(eng / "agent"),
                 manifest_sha256=sha(job / f"app/data/{DATASET}/split_manifest.json"), runtime=iso.check_runtime())
    return proof


def collect(job, rows, proof):
    """Read the native KB read-only; a successful CLI exit is not acceptance."""
    root, out = job / f"runs/{DATASET}", []
    with sqlite3.connect((root / "kb.sqlite").resolve().as_uri() + "?mode=ro", uri=True) as db:
        if db.execute("pragma integrity_check").fetchone() != ("ok",):
            raise ValueError("damaged AutoSim KB")
        marks = db.execute("""select e.iteration,e.attemptId,e.simulationId,e.parentId,s.runCode,s.metrics
             from exploration_marks e left join simulations s on s.id=e.simulationId
             where e.datasetId=? order by e.iteration""", (DATASET,)).fetchall()
        if len(marks) != len(rows):
            raise ValueError("unexpected proposal count")
        for i, (iteration, attempt, sim, parent, code, stats) in enumerate(marks):
            path = root / "attempts" / attempt
            event = json.loads((path / "event.json").read_text())
            text = (path / "candidate.py").read_text()
            box = event["executionProvenance"]["sandbox"]
            if box.get("actual") is not True or box.get("reason") != "bwrap" or \
                    event["executionProvenance"]["resolvedCommandSha256"] != proof["agent_sha256"]:
                raise ValueError("unverified proposer isolation or identity")
            declared = "# PARENT: " + parent + "\n" if parent else ""
            if iteration != i or text.rstrip() != (declared + law.program(rows[i]["scheme"])).rstrip():
                raise ValueError("generated code differs from the registered scheme")
            ev = event["eval"]
            admitted = bool(sim and event["decision"]["admitted"] and all(ev.get(k) is True for k in ("ran", "shapeOk", "finite")))
            val = ev.get("valRmse")
            if admitted and (not math.isfinite(val) or json.loads(stats)["valRmse"] != val or text != code):
                raise ValueError("invalid native metric or unbound code")
            out.append({"candidate": rows[i], "iteration": i, "attempt": attempt, "native_id": sim, "parent": parent,
                        "candidate_sha256": sha(path / "candidate.py"), "event_sha256": sha(path / "event.json"),
                        "native_admitted": admitted, "native_val_rmse": val})
    return out


JUDGE_SRC = r'''
import json, sys, time
from fractions import Fraction
import numpy as np
sys.path.insert(0, "/job")
import law
res = {}
for scheme in law.SCHEMES:
    ns = {}
    exec(compile(open(f"/job/cand_{scheme}.py").read(), scheme, "exec"), ns)
    ok, worst, t = True, 0.0, []
    for a, c, tau, p, steps in json.load(open("/job/judge_cases.json")):
        want = [float(x) for x in law.truth(Fraction(a), Fraction(c), tau, p, steps)]
        sc = np.array([a, c, tau, p, 0.0])
        for _ in range(3):
            t0 = time.perf_counter()
            got = ns["rollout"](np.zeros((1, 1)), sc, 1.0, steps).reshape(-1)
            t.append(time.perf_counter() - t0)
        ok &= all(float(g) == w for g, w in zip(got, want[1:])) and len(got) == steps
        worst = max(worst, max(abs(float(g) - w) for g, w in zip(got, want[1:])))
    res[scheme] = {"bit_exact": ok, "max_abs_error": worst, "median_s_per_case": sorted(t)[len(t) // 2]}
print(json.dumps(res))
'''


def judge(job):
    iso = foundry()
    jd = job.parent / (job.name + "-judge")
    jd.mkdir()
    shutil.copy2(HERE / "law.py", jd / "law.py")
    for s in law.SCHEMES:
        (jd / f"cand_{s}.py").write_text(law.program(s))
    (jd / "judge_cases.json").write_text(json.dumps(JUDGE))
    (jd / "judge.py").write_text(JUDGE_SRC)
    return json.loads(iso.run(jd, ["python3", "-I", "/job/judge.py"], "judge", timeout=300).strip().splitlines()[-1])


def native(out):
    # One native run per scheme: the schemes are exact, so AutoSim reports the problem solved
    # (val RMSE 0 <= --solved-rmse 0) after the first iteration and would never reach the next.
    out = Path(out).resolve()
    native_rows, proofs, kbs = [], {}, {}
    for scheme in law.SCHEMES:
        rows = [{"mode": "Numerical", "scheme": scheme}]
        job = out / f"job_{scheme}"
        proofs[scheme] = stage(job, rows)
        foundry().run(job, ["autosim", "run", "--app", "app", "--datasets", DATASET, "--agent", "/job/adapter/agent",
                            "--iterations", "1", "--no-analysis-content", "--solved-rmse", "0",
                            "--kb", f"runs/{DATASET}/kb.sqlite"], "run", timeout=600)
        native_rows += collect(job, rows, proofs[scheme])
        kbs[scheme] = sha(job / f"runs/{DATASET}/kb.sqlite")
    verdict = judge(out / "job")
    for r in native_rows:
        v = verdict[r["candidate"]["scheme"]]
        r["independent"] = v
        r["eligible"] = bool(r["native_admitted"] and r["native_val_rmse"] == 0 and v["bit_exact"])
    report = {"schema": "metroflow.q12.autosim_native.v1", "dataset": DATASET, "proofs": proofs,
              "candidates": native_rows, "kb_sha256": kbs,
              "promotion": "none (eligibility only; adoption is a separate reviewed commit)"}
    (out / "native_report.json").write_text(json.dumps(report, indent=1))
    print(json.dumps({r["candidate"]["scheme"]: [r["native_val_rmse"], r["independent"]["bit_exact"],
                      r["independent"]["median_s_per_case"], r["eligible"]] for r in native_rows}))


def boxed(argv, ro, rw, cwd, extra_env=()):
    timed = ["/usr/bin/time", "-f", "%e %U %S %M", "-o", str(Path(rw) / "time.txt")] + argv
    if os.environ.get("Q12_UNBOXED") == "1":
        # GPU lanes: the sandbox has no NVIDIA devices, so both arms run unsandboxed alike.
        env = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", **dict(extra_env)}
        for k in ("METROFLOW_QIM_EVENT_FAST", "METROFLOW_QIM_QUEUE_CERT", "RAYON_NUM_THREADS"):
            if k in os.environ:
                env[k] = os.environ[k]
        p = subprocess.run(timed, capture_output=True, text=True, cwd=cwd, env=env)
        (Path(rw) / "stdout.txt").write_text(p.stdout)
        if p.returncode:
            raise RuntimeError(f"{argv[0]} exit {p.returncode}: {p.stderr[-400:]}")
        wall, user, sys_s, _ = (Path(rw) / "time.txt").read_text().split()[-4:]
        return float(wall), float(user) + float(sys_s)
    opts = ["/usr/bin/bwrap", "--die-with-parent", "--unshare-all", "--new-session", "--clearenv",
            "--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin", "--symlink", "usr/lib", "/lib",
            "--symlink", "usr/lib64", "/lib64", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"]
    for p in ro:
        opts += ["--ro-bind", str(p), str(p)]
    opts += ["--bind", str(rw), str(rw), "--chdir", str(cwd), "--setenv", "PATH", "/usr/bin", "--setenv", "LANG", "C.UTF-8"]
    for k in ("METROFLOW_QIM_EVENT_FAST", "METROFLOW_QIM_QUEUE_CERT", "RAYON_NUM_THREADS"):
        if k in os.environ:
            opts += ["--setenv", k, os.environ[k]]
    for k, v in extra_env:
        opts += ["--setenv", k, v]
    # CPU time of a process inside the PID namespace does not reach our rusage, so GNU time
    # measures the measured process itself (wall, user, system seconds, peak RSS KiB).
    p = subprocess.run(opts + ["--"] + timed, capture_output=True, text=True)
    (Path(rw) / "stdout.txt").write_text(p.stdout)
    if p.returncode:
        raise RuntimeError(f"{argv[0]} exit {p.returncode}: {p.stderr[-400:]}")
    wall, user, sys_s, rss = (Path(rw) / "time.txt").read_text().split()[-4:]
    return float(wall), float(user) + float(sys_s)


def day_content_sha256(day):
    """Hash of a QIM day file without its own measurements: the executable hash, wall times
    (total, per hour, per phase) and peak RSS. Everything simulated stays in the hash."""
    day = dict(day)
    for k in ("executable_sha256", "peak_rss_bytes", "timing_s", "wall_s"):
        day.pop(k, None)
    day["hourly"] = [{k: v for k, v in h.items() if k != "wall_s"} for h in day.get("hourly", [])]
    return hashlib.sha256(json.dumps(day, sort_keys=True).encode()).hexdigest()


def lane(kind, a, b, out, items):
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=False)
    dirs = {"A": Path(a).resolve(), "B": Path(b).resolve()}
    rows = []
    for item in items:
        item = Path(item).resolve()
        for slot, arm in enumerate(ORDER):
            d = out / f"{item.stem}.{slot}{arm}"
            d.mkdir()
            if kind == "fabric":
                argv = [str(dirs[arm] / "metroflow-morph-city"), "fabric-city", str(item), str(d / "out.json")]
                ro = [dirs[arm], item.parent]
            else:
                src, until = item, os.environ.get("Q12_QIM_UNTIL", "28800")
                spec = f"kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;mm={src}/closure0.mm.json"
                os.environ["METROFLOW_QIM_EVENT_FAST"] = "1"
                os.environ["METROFLOW_QIM_QUEUE_CERT"] = str(d / "locks.json")
                argv = [str(dirs[arm] / "metroflow-qim-run"), "--threads=1", f"{src}/closure0.manifest.sparse.json",
                        until, str(d / "out.json"), until, spec]
                ro = [dirs[arm], src]
            # Q12_B_ENV="K=V,K2=V2" sets environment for the candidate arm only (e.g. the CUDA backend).
            b_env = [tuple(kv.split("=", 1)) for kv in os.environ.get("Q12_B_ENV", "").split(",") if kv]
            wall, cpu = boxed(argv, ro, d, d, b_env if arm == "B" else ())
            row = {"item": item.name, "slot": slot, "arm": arm, "wall_s": wall, "cpu_s": cpu,
                   "out_sha256": sha(d / "out.json"), "bin_sha256": sha(argv[0])}
            if kind == "fabric":  # fabric-city prints its own measurement time, I/O excluded
                row["inner_wall_s"] = json.loads((d / "stdout.txt").read_text())["wall_s"]
            else:
                day = json.loads((d / "out.json").read_text())
                row["out_sha256"] = day_content_sha256(day)
                row["state_sha256"] = [s["sha256"] for s in day["state_digests"]]
            rows.append(row)
    med = lambda xs: sorted(xs)[len(xs) // 2]
    summary = {}
    for item in {r["item"] for r in rows}:
        rr = [r for r in rows if r["item"] == item]
        keys = ("wall_s", "cpu_s", "inner_wall_s") if kind == "fabric" else ("wall_s", "cpu_s")
        summary[item] = {"identical": len({r["out_sha256"] for r in rr}) == 1,
                         **{f"{k}_{arm}": med([r[k] for r in rr if r["arm"] == arm]) for k in keys for arm in "AB"}}
        if kind == "qim":  # the engine's own state digests, as in the C05 contract
            summary[item]["state_identical"] = len({tuple(r["state_sha256"]) for r in rr}) == 1
    report = {"schema": "metroflow.q12.lane.v1", "kind": kind, "order": ORDER, "bins": {k: str(v) for k, v in dirs.items()},
              "sandbox": os.environ.get("Q12_UNBOXED") != "1", "candidate_env": os.environ.get("Q12_B_ENV", ""),
              "load1_end": os.getloadavg()[0], "rows": rows, "summary": summary,
              "all_identical": all(s["identical"] for s in summary.values()), "promotion": "none"}
    (out / "lane_report.json").write_text(json.dumps(report, indent=1))
    tot = {f"{k}_{arm}": sum(s[f"{k}_{arm}"] for s in summary.values()) for k in keys for arm in "AB"}
    print(json.dumps({"all_identical": report["all_identical"], **{k: round(v, 3) for k, v in tot.items()}}))


if __name__ == "__main__":
    if sys.argv[1:2] == ["native"] and len(sys.argv) == 3:
        native(sys.argv[2])
    elif sys.argv[1:2] == ["lane"] and len(sys.argv) >= 7 and sys.argv[2] in ("fabric", "qim"):
        lane(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5], sys.argv[6:])
    else:
        sys.exit(__doc__)
