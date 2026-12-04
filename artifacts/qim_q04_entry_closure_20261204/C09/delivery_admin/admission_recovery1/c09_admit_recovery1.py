#!/usr/bin/env python3
"""One-use recovery of C09 admission cwd handling; --help performs no work."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import sys
import types

RAW = Path("/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204")
PUB = RAW / "C09_publication"
ORIGINAL = PUB / "c09_admit.py"
ORIGINAL_SHA = "aaae6eacdf745cb588b4371a7c499fb94cab2b9decc2e98049aa4d3019f10e8e"
INPUTS = PUB / "C09_RECOVERY1_INPUTS.json"
OLD = RAW / "C09_plan_admission/final_run"
ATTEMPT = RAW / "C09_plan_admission/final_run_recovery1"
BUILD_ARGS = [
    "build", "--release", "--locked", "--offline", "--verbose",
    "-p", "metroflow-control", "--bin", "metroflow", "--message-format=json",
]


def load_original():
    if ORIGINAL.resolve(strict=True) != ORIGINAL or not ORIGINAL.is_file():
        raise RuntimeError("original helper is not the canonical regular file")
    source = ORIGINAL.read_bytes()
    if hashlib.sha256(source).hexdigest() != ORIGINAL_SHA:
        raise RuntimeError("original helper differs from the reviewed exact bytes")
    # Execute the already pinned bytes as a module; its __main__ entry is not run.
    module = types.ModuleType("q04_original_c09_admit")
    module.__file__ = str(ORIGINAL)
    exec(compile(source, str(ORIGINAL), "exec"), module.__dict__)
    return module


def old_attempt_guard(m, recovery):
    m.pinned(ORIGINAL, ORIGINAL_SHA)
    m.require(recovery["original_helper_path"] == str(ORIGINAL)
              and recovery["original_helper_sha256"] == ORIGINAL_SHA
              and recovery["original_attempt_path"] == str(OLD),
              "recovery original-helper/attempt identity")
    files = recovery["original_attempt_files"]
    observed = {str(p) for p in OLD.rglob("*") if p.is_file()}
    m.require(observed == set(files), "original failed attempt file set changed")
    for name, expected in files.items():
        m.pinned(Path(name), expected)
    failure = m.strict_load(OLD / "FAILED.json")
    m.require(failure == {
        "automatic_retry": False,
        "error_type": "FileNotFoundError",
        "full_q04_completion": False,
        "message": "[Errno 2] No such file or directory: 'crates'",
        "preserved_source_edits_and_outputs_require_explicit_review": True,
    }, "this recovery does not match the reviewed original failure")
    m.require((OLD / "control_build.exit").read_bytes() == b"0\n",
              "original actual control build did not exit0")
    old_messages = [
        m.json.loads(line)
        for line in (OLD / "control_build.stdout").read_text().splitlines() if line.strip()
    ]
    m.require(any(v.get("reason") == "build-finished" and v.get("success") is True
                  for v in old_messages), "original Cargo completion missing")
    m.require(not os.path.lexists(OLD / "source_inventory.json")
              and not os.path.lexists(OLD / "ADMISSION_COMPLETE.json"),
              "original attempt advanced beyond the reviewed failure")
    launch = m.strict_load(OLD / "control_build.launch.json")
    m.require(launch["cwd"] == str(m.REPO)
              and launch["argv"][1:] == BUILD_ARGS
              and launch["environment"]["CARGO_TARGET_DIR"] == str(m.TARGET)
              and launch["environment"]["CARGO_BUILD_JOBS"] == "2",
              "original actual build configuration differs")
    return launch


def copied_science_guard(m, scientific_sha, gate):
    destination = m.REPO / m.DEST_REL
    m.require(destination.is_dir() and destination.resolve(strict=True) == destination,
              "original exact scientific copy directory missing")
    expected = {"SCIENTIFIC_GATE.json": scientific_sha, **gate["component_reports"]}
    observed = {p.relative_to(destination).as_posix()
                for p in destination.rglob("*") if p.is_file()}
    m.require(observed == set(expected), "copied scientific file set changed")
    for name, digest in expected.items():
        m.pinned(destination / name, digest)


def build_environment(m, old_launch):
    for key, value in os.environ.items():
        if key.startswith(("CARGO_PROFILE_", "CARGO_TARGET_")) and key != "CARGO_TARGET_DIR":
            m.require(not value, f"unreviewed build override: {key}")
    for key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTDOCFLAGS",
                "CARGO_ENCODED_RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER",
                "RUSTC_WORKSPACE_WRAPPER", "RUSTUP_TOOLCHAIN", "CARGO_BUILD_TARGET",
                "CARGO_BUILD_RUSTFLAGS", "CARGO_BUILD_RUSTC", "CARGO_BUILD_RUSTC_WRAPPER",
                "CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER"):
        m.require(not os.environ.get(key), f"unreviewed compiler override: {key}")
    for key, default in (("CARGO_HOME", "/home/cosmosapjw/.cargo"),
                         ("RUSTUP_HOME", "/home/cosmosapjw/.rustup")):
        m.require(os.environ.get(key, default) == default, f"unreviewed config root: {key}")
    env = os.environ.copy()
    env.update(CARGO_BUILD_JOBS="2", CARGO_TARGET_DIR=str(m.TARGET))
    cargo, rustc = shutil.which("cargo"), shutil.which("rustc")
    m.require(cargo and rustc and Path("/usr/bin/time").is_file(),
              "required build/measurement tools missing")
    m.require(cargo == old_launch["argv"][0], "Cargo launcher differs from original build")
    return env, cargo, rustc


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scientific-sha", required=True)
    parser.add_argument("--reviewed-inputs-sha", required=True)
    parser.add_argument("--recovery-inputs-sha", required=True)
    args = parser.parse_args()
    m = load_original()
    m.pinned(INPUTS, args.recovery_inputs_sha)
    recovery = m.strict_load(INPUTS)
    m.require(recovery["schema"] == "q04-c09-admission-recovery1-reviewed-inputs-v1"
              and recovery["original_review_path"] == str(m.REVIEW)
              and recovery["original_review_sha256"] == args.reviewed_inputs_sha
              and recovery["scientific_gate_path"] == str(m.SCI)
              and recovery["scientific_gate_sha256"] == args.scientific_sha,
              "reviewed recovery input identities")
    old_launch = old_attempt_guard(m, recovery)
    m.pinned(m.REVIEW, args.reviewed_inputs_sha)
    review = m.strict_load(m.REVIEW)
    edits = m.strict_load(OLD / "allowed_edits.json")
    paths = {str(m.GATE), str(m.PLAN), str(m.SSOT)}
    m.require(set(edits["before"]) == paths and set(edits["after"]) == paths,
              "original allowed-edits domain changed")
    for name in paths:
        m.require(edits["before"][name] == review["guarded_files"][name],
                  "original allowed edit does not start at reviewed source")
        m.pinned(OLD / "originals" / Path(name).name, edits["before"][name])
    overrides = edits["after"]
    m.guard(review, overrides)
    m.pinned(m.REPO / m.PRIOR_REL, m.PRIOR_SHA)
    gate = m.scientific(args.scientific_sha)
    copied_science_guard(m, args.scientific_sha, gate)
    request = m.strict_load(OLD / "request.json")
    m.require(request["helper_sha256"] == ORIGINAL_SHA
              and request["scientific_gate_sha256"] == args.scientific_sha
              and request["reviewed_inputs_sha256"] == args.reviewed_inputs_sha,
              "original request does not match the reviewed recovery")
    m.require(m.TARGET.is_dir() and m.TARGET.resolve(strict=True) == m.TARGET,
              "intended existing TARGET unavailable")
    for path in (ATTEMPT, m.BIN, m.ADMISSION / "final_plan_validation.json",
                 m.ADMISSION / "final_plan_provenance.json"):
        m.require(not os.path.lexists(path), f"output is not fresh; no retry/overwrite: {path}")
    env, cargo, rustc = build_environment(m, old_launch)
    launcher_cwd = str(Path.cwd())
    ATTEMPT.mkdir()
    try:
        m.new_json(ATTEMPT / "request.json", {
            "schema": "metroflow-c09-one-use-admission-recovery-request-v1",
            "helper_path": str(Path(__file__).resolve()), "helper_sha256": m.sha(__file__),
            "original_helper_path": str(ORIGINAL), "original_helper_sha256": ORIGINAL_SHA,
            "recovery_inputs_path": str(INPUTS), "recovery_inputs_sha256": args.recovery_inputs_sha,
            "reviewed_inputs_path": str(m.REVIEW), "reviewed_inputs_sha256": args.reviewed_inputs_sha,
            "scientific_gate_path": str(m.SCI), "scientific_gate_sha256": args.scientific_sha,
            "original_attempt_path": str(OLD),
            "original_attempt_files": recovery["original_attempt_files"],
            "cause": recovery["cause"], "repair": recovery["repair"],
            "launcher_cwd": launcher_cwd, "original_build_cwd": old_launch["cwd"],
            "dependency_resolution_cwd": str(m.REPO), "target": str(m.TARGET),
            "source_edits_reused_unchanged": overrides,
            "administrative_only": True, "full_q04_completion": False,
        })
        # The sole path-resolution repair: match the real Cargo/compiler cwd.
        # Unchanged original dependencies()/compile_inventory() now resolve
        # emitted relative paths in the same directory used by actual build.
        os.chdir(m.REPO)
        m.require(Path.cwd().resolve(strict=True) == m.REPO, "compiler cwd unavailable")
        toolchain = {}
        for label, argv in (("rustc", [rustc, "-vV"]), ("cargo", [cargo, "--version"]),
                            ("sysroot", [rustc, "--print", "sysroot"])):
            rec = m.run(argv, ATTEMPT / label, env)
            m.require(rec["exit_code"] == 0, f"{label} identity invocation failed")
            toolchain[label] = rec
        sysroot = Path(Path(toolchain["sysroot"]["stdout_path"]).read_text().strip())
        m.require(sysroot.is_absolute(), "compiler sysroot missing")
        toolchain["rustc_binary"] = {
            "path": str(sysroot / "bin/rustc"), "sha256": m.sha(sysroot / "bin/rustc")}
        toolchain["cargo_binary"] = {
            "path": str(sysroot / "bin/cargo"), "sha256": m.sha(sysroot / "bin/cargo")}
        m.guard(review, overrides)
        gate = m.scientific(args.scientific_sha)
        copied_science_guard(m, args.scientific_sha, gate)
        build = m.run([cargo, *BUILD_ARGS], ATTEMPT / "control_build", env)
        m.require(build["exit_code"] == 0, "actual control release build failed; outputs preserved")
        m.guard(review, overrides)
        m.require(Path.cwd().resolve(strict=True) == Path(old_launch["cwd"]),
                  "dep-info resolution differs from actual build cwd")
        inventory, built = m.compile_inventory(review, Path(build["stdout_path"]))
        inventory["build_invocation"] = build
        inventory["toolchain"] = toolchain
        inventory_path = ATTEMPT / "source_inventory.json"
        m.new_json(inventory_path, inventory)
        m.BIN.mkdir()
        executable = m.BIN / "metroflow"
        m.copy_exact(built, executable, m.sha(built), 0o555)
        m.new_json(m.BIN / "binary_lock.json", {
            "executable_path": str(executable), "executable_sha256": m.sha(executable),
            "source_inventory_path": str(inventory_path), "source_inventory_sha256": m.sha(inventory_path),
            "scientific_gate_sha256": args.scientific_sha,
            "administrative_control_only": True,
            "original_scientific_validator_unchanged": m.IDENTITY["validator_sha256"],
        })
        native = m.run([str(executable), "plan", "validate", "--root", str(m.REPO)],
                       ATTEMPT / "native_plan", env, m.ADMISSION / "final_plan_validation.json")
        provenance = dict(native, executable_path=str(executable), executable_sha256=m.sha(executable),
                          plan_path=str(m.PLAN), plan_sha256=m.sha(m.PLAN),
                          scientific_gate_sha256=args.scientific_sha,
                          source_inventory_path=str(inventory_path), source_inventory_sha256=m.sha(inventory_path))
        m.new_json(m.ADMISSION / "final_plan_provenance.json", provenance)
        m.require(native["exit_code"] == 0, "native PLAN admission failed; actual result preserved")
        observed = m.strict_load(m.ADMISSION / "final_plan_validation.json")
        m.require(observed.get("version") == "1.3.0"
                  and observed.get("status") == "ACTIVE_CONTRACT_VALIDATED"
                  and observed.get("release_accepted") is False,
                  "native result is not scoped PLAN1.3 admission")
        front_env = env.copy()
        front_env.update(PYTHONPATH=str(m.REPO / "frontend/src"), PYTHONNOUSERSITE="1",
                         PYTHONDONTWRITEBYTECODE="1")
        frontend = m.run([sys.executable, "-B", "-m", "metroflow.v1", "--bin-dir", str(m.BIN),
                          "plan", "validate", "--root", str(m.REPO)],
                         ATTEMPT / "frontend_plan", front_env)
        m.require(frontend["exit_code"] == 0, "actual Python frontend forwarding failed")
        m.require(Path(native["stdout_path"]).read_bytes() == Path(frontend["stdout_path"]).read_bytes(),
                  "actual native/frontend stdout differs")
        m.require(Path(native["stderr_path"]).read_bytes() == Path(frontend["stderr_path"]).read_bytes(),
                  "actual native/frontend stderr differs")
        m.guard(review, overrides)
        gate = m.scientific(args.scientific_sha)
        copied_science_guard(m, args.scientific_sha, gate)
        old_attempt_guard(m, recovery)
        for row in inventory["files"]:
            m.pinned(Path(row["path"]), row["sha256"])
        m.new_json(ATTEMPT / "ADMISSION_COMPLETE.json", {
            "schema": "metroflow-c09-actual-plan-admission-v1",
            "scientific_gate_sha256": args.scientific_sha,
            "native_provenance_path": str(m.ADMISSION / "final_plan_provenance.json"),
            "native_provenance_sha256": m.sha(m.ADMISSION / "final_plan_provenance.json"),
            "frontend": frontend, "stdout_byte_equal": True, "stderr_byte_equal": True,
            "scientific_scope_admitted": True, "publication_and_backup_pending": True,
            "full_q04_completion": False, "new_physical_processes": 0,
            "recovery_inputs_path": str(INPUTS), "recovery_inputs_sha256": args.recovery_inputs_sha,
            "original_failed_attempt_preserved": True,
        })
        print(m.json.dumps({
            "admission_complete": str(ATTEMPT / "ADMISSION_COMPLETE.json"),
            "plan_provenance_sha256": m.sha(m.ADMISSION / "final_plan_provenance.json"),
            "full_q04_completion": False}, ensure_ascii=False))
    except BaseException as exc:
        failure = ATTEMPT / "FAILED.json"
        if not failure.exists():
            m.new_json(failure, {
                "error_type": type(exc).__name__, "message": str(exc),
                "full_q04_completion": False, "automatic_retry": False,
                "preserved_source_edits_and_outputs_require_explicit_review": True,
                "original_failed_attempt_path": str(OLD),
            })
        raise


if __name__ == "__main__":
    main()
