#!/usr/bin/env python3
"""Re-execute the original matched simulations with opt-in class stock observation."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

def sha(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def replay(original, destination, binary):
    destination.mkdir()
    launch = json.loads((original / "launch.json").read_text())
    inputs = launch["inputs"]
    for path, expect in inputs.items():
        if sha(path) != expect:
            raise ValueError("original launch input changed: " + path)
    def remap(x):
        return x.replace(str(original), str(destination))
    argv = [str(binary) if item.endswith("/bin/metroflow-qim-run") else remap(item)
            for item in launch["argv"]]
    env = {key: remap(value) for key, value in launch["env"].items()}
    env["METROFLOW_QIM_STREAM_CLASSES"] = "1"
    receipt = {"original": str(original), "argv": argv, "env": env, "inputs": inputs,
               "binary_sha256": sha(binary),
               "original_launch_sha256": sha(original / "launch.json"),
               "observer_source_sha256": sha(Path(__file__).resolve().parents[2] /
                    "crates/metroflow-rust/src/v1_qim_stream.rs")}
    (destination / "launch.json").write_text(json.dumps(receipt, indent=2) + "\n")
    with (destination / "stdout").open("xb") as out, (destination / "stderr").open("xb") as err:
        run = subprocess.run(argv, env={**os.environ, **env}, stdout=out, stderr=err)
    receipt["returncode"] = run.returncode
    receipt["binary_unchanged"] = receipt["binary_sha256"] == sha(binary)
    receipt["inputs_unchanged"] = all(sha(key) == value for key, value in inputs.items())
    (destination / "process.json").write_text(json.dumps(receipt, indent=2) + "\n")
    if run.returncode or not receipt["binary_unchanged"] or not receipt["inputs_unchanged"]:
        raise RuntimeError("replay failed: " + str(destination))
    return destination

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("prior", type=Path)
    p.add_argument("new", type=Path)
    p.add_argument("native_binary", type=Path)
    a = p.parse_args()
    a.new.mkdir(exist_ok=False, parents=True)
    binary = a.new / "metroflow-qim-run"
    shutil.copy2(a.native_binary, binary)
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(replay, a.prior / "city" / f"A11_M_H{i}_B2_PS7_DT5", a.new / arm, binary)
                for i, arm in enumerate(("baseline", "detour"))]
        for job in jobs:
            print(job.result(), flush=True)

if __name__ == "__main__":
    main()
