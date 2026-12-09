"""Compare native clock receipts for one matrix cell in a fresh output directory."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path


def run_cell(binary, manifest, spec, out, end):
    out.mkdir(parents=True, exist_ok=False)
    mid = end // 2
    checkpoint = out / "mid.qim"
    receipts = {}

    def run(label, threads, *args):
        path = out / f"{label}.json"
        cmd = [
            "timeout", "--kill-after=5s", "7200", "prlimit", "--as=8589934592",
            "--", binary, f"--threads={threads}", *args,
        ]
        with (out / f"{label}.stdout").open("xb") as stdout:
            subprocess.run(cmd, check=True, stdout=stdout)
        data = json.loads(path.read_bytes())
        if data["threads"] != threads or not 0 < data["peak_rss_bytes"] < 2**32:
            raise ValueError(f"{label}: thread or RSS gate failed")
        if data.get("ablation_flags"):
            raise ValueError(f"{label}: unexpected ablation")
        receipts[label] = {k: data[k] for k in (
            "time_s", "threads", "peak_rss_bytes", "wall_s", "manifest_sha256",
            "executable_sha256", "run_spec", "model_identity",
        )}
        return data

    def digests(data):
        return [(d["time_s"], d["sha256"]) for d in data["state_digests"]]

    single = run("t1", 1, manifest, str(end), out / "t1.json", f"{mid},{end}", spec)
    parallel = run("t8", 8, manifest, str(end), out / "t8.json", f"{mid},{end}", spec)
    saved = run("save", 1, "--save", manifest, str(mid), spec, checkpoint, out / "save.json")
    resumed = run("resume", 8, "--resume", manifest, checkpoint, str(end), spec, out / "resume.json")
    with checkpoint.open("rb") as stream:
        magic = stream.read(8)
        stream.seek(0)
        checkpoint_sha = hashlib.file_digest(stream, "sha256").hexdigest()
    if magic != (b"QIMSTAT5" if "transfers=live" in spec.split(";") else b"QIMSTAT4"):
        raise ValueError("checkpoint format mismatch")
    expected = digests(single)
    if ([t for t, _ in expected] != [mid, end] or digests(parallel) != expected
            or digests(resumed) != expected[1:] or saved["time_s"] != mid
            or resumed["resumed_from_s"] != mid
            or {checkpoint_sha, saved["sha256"], resumed["resumed_state_sha256"]} != {expected[0][1]}):
        raise ValueError("thread or restart state digests differ")
    for key in ("manifest_sha256", "executable_sha256", "model_identity", "run_spec"):
        if len({r[key] for r in receipts.values()}) != 1:
            raise ValueError(f"{key} differs across processes")
    summary = {"state_digests": expected, "checkpoint_format": magic.decode(), "runs": receipts}
    (out / "parity.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--spec", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--end-s", type=int, default=86400)
    args = parser.parse_args()
    if args.end_s < 2 or args.end_s % 2:
        parser.error("--end-s must be positive and divisible by two")
    run_cell(args.bin, args.manifest, args.spec, args.out, args.end_s)
