#!/usr/bin/env python3
"""One-use C09 admission helper. Prepared only; --help performs no work."""
import argparse
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
from zoneinfo import ZoneInfo

REPO = Path("/home/cosmosapjw/metroflow_q04_entry_closure_20261204")
RAW = Path("/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204")
TARGET = Path("/home/cosmosapjw/metroflow_q04_native_economy_target_20261204")
PUB = RAW / "C09_publication"
ADMISSION = RAW / "C09_plan_admission"
ATTEMPT = ADMISSION / "final_run"
BIN = RAW / "bin_c09_plan_final"
SCI = RAW / "completion_v2/SCIENTIFIC_GATE.json"
PRIOR_REL = "artifacts/qim_q04_entry_closure_20261204/C09/PLAN_1_2.json"
DEST_REL = "artifacts/qim_q04_entry_closure_20261204/C09/completion"
PLAN = REPO / "docs/qim/PLAN.json"
SSOT = REPO / "docs/qim/RESEARCH_SSOT_KO.md"
GATE = REPO / "crates/metroflow-control/src/q04_gate.rs"
STRICT = REPO / "crates/metroflow-rust/src/bin/qim_adaptive_growth/strict_json.rs"
REVIEW = PUB / "C09_REVIEWED_INPUTS.json"
PRIOR_SHA = "861c9f5ee21ecda7ed6db85bf314b31693a661375b34d7457b9e4761d90a01a9"
COMPONENTS = (
    "entry_native/ENTRY_GATE.json", "allocation_audit.json",
    "all_epoch_audit.json", "frontier_audit.json", "physical_audits.json",
    "effects_audit.json", "slow_restart_audit.json", "resource_audit.json",
)
GATES = (
    "original_nodewait_native_prerequisite", "native_calibrated_allocation_fixtures",
    "all_three_actual_26_update_trajectories", "all_six_actual_sensitivity_paths",
    "all_four_actual_12_update_witness_paths", "actual_selected_frontier_epoch15_to16",
    "all_seven_final_physical_input_obligations", "same_saved_inputs_effects_on_both_grids",
    "full_slow_state_restart_native13_to14", "all_owned_attempt_resources",
    "original_v1_failure_preserved", "consumed_inputs_unchanged",
    "all_consumed_modern_engine_processes_censused",
)
IDENTITY = {
    "schema": "metroflow-full-q04-scientific-gate-v1",
    "contract_sha256": "5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556",
    "original_producer_sha256": "7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9",
    "validator_sha256": "a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5",
    "compiled_completion_module_sha256": "5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447",
    "new_physical_processes": 0, "final_subject_count": 7,
    "all_epoch_job_count": 13, "actual_frontier_epochs": 1,
    "unique_full_day_repetition_processes": 18,
}
ENV_KEYS = (
    "PATH", "CARGO_TARGET_DIR", "CARGO_BUILD_JOBS", "CARGO_INCREMENTAL",
    "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTDOCFLAGS",
    "CARGO_ENCODED_RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER", "RUSTUP_TOOLCHAIN", "CARGO_BUILD_TARGET",
    "CC", "CXX", "AR", "LD", "CFLAGS", "CXXFLAGS", "LDFLAGS",
    "PYTHONPATH", "PYTHONNOUSERSITE", "PYTHONDONTWRITEBYTECODE",
)


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sha(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def valid_sha(s):
    return isinstance(s, str) and len(s) == 64 and all(c in "0123456789abcdef" for c in s)


def pinned(path, expected):
    path = Path(path)
    require(valid_sha(expected), f"invalid SHA: {path}")
    require(path.is_absolute() and path.resolve(strict=True) == path and path.is_file(),
            f"not an original canonical regular file: {path}")
    require(sha(path) == expected, f"hash changed: {path}")


def strict_load(path):
    def pairs(rows):
        out = {}
        for key, value in rows:
            require(key not in out, f"duplicate JSON key {key} in {path}")
            out[key] = value
        return out
    def invalid(value):
        raise RuntimeError(f"nonfinite JSON {value} in {path}")
    return json.loads(Path(path).read_text(), object_pairs_hook=pairs, parse_constant=invalid)


def new_bytes(path, content, mode=0o444):
    path = Path(path)
    require(path.parent.resolve(strict=True) == path.parent, f"output parent link: {path}")
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "wb") as stream:
        stream.write(content)
        stream.flush()
        os.fsync(stream.fileno())
    path.chmod(mode)


def new_json(path, content):
    new_bytes(path, (json.dumps(content, ensure_ascii=False, indent=2, sort_keys=True,
                                allow_nan=False) + "\n").encode())


def copy_exact(old, new, expected, mode=0o444):
    pinned(old, expected)
    data = Path(old).read_bytes()
    require(digest(data) == expected, f"copy source changed: {old}")
    new_bytes(new, data, mode)
    pinned(old, expected)
    pinned(new, expected)


def guard(review, overrides=None):
    overrides = overrides or {}
    observed = sorted(str(p) for p in (REPO / "crates/metroflow-control").rglob("*.rs"))
    require(observed == review["control_rs_paths"], "reviewed control Rust file set changed")
    for name, expected in review["guarded_files"].items():
        pinned(Path(name), overrides.get(name, expected))
    for name in review["absent_config_paths"]:
        require(not os.path.lexists(name), f"new unreviewed build config: {name}")


def scientific(expected):
    # The caller supplies the actual native authority's exact receipt hash.
    # These transport guards do not reproduce or replace native science.
    pinned(SCI, expected)
    g = strict_load(SCI)
    for key, value in IDENTITY.items():
        require(type(g.get(key)) is type(value) and g[key] == value, f"SCI identity/scope: {key}")
    for key in ("scientific_q04_pass", "native_scientific_consumer", "publication_and_backup_pending"):
        require(g.get(key) is True, f"SCI incomplete: {key}")
    require(g.get("full_q04_completion") is False, "SCI/admin status conflated")
    require(set(g.get("gates", {})) == set(GATES), "SCI exact thirteen gates")
    require(all(g["gates"][key] is True for key in GATES), "SCI has a failed gate")
    require(set(g.get("component_reports", {})) == set(COMPONENTS), "SCI exact eight reports")
    for name in COMPONENTS:
        pinned(SCI.parent / name, g["component_reports"][name])
    require(isinstance(g.get("consumed_files"), dict) and g["consumed_files"], "SCI input pins missing")
    require(not {str(GATE), str(PLAN), str(SSOT)}.intersection(g["consumed_files"]),
            "planned admission edit would alter a native consumed input")
    return g


def run(argv, stem, env, stdout=None):
    """One actual invocation, preserving every result without scientific receipt suffixes."""
    stdout = Path(stdout) if stdout else Path(str(stem) + ".stdout")
    stderr = Path(str(stem) + ".stderr")
    timing = Path(str(stem) + ".time")
    for p in (stdout, stderr, timing, Path(str(stem) + ".exit"), Path(str(stem) + ".launch.json")):
        require(not os.path.lexists(p), f"nonfresh invocation output: {p}")
    start = dt.datetime.now(dt.timezone.utc).isoformat()
    new_json(Path(str(stem) + ".launch.json"), {
        "argv": argv, "cwd": str(REPO), "started_utc": start,
        "environment": {k: env.get(k) for k in ENV_KEYS},
        "measurement_argv_prefix": ["/usr/bin/time", "-v", "-o", str(timing)],
        "administrative_command": True, "new_physical_processes": 0,
    })
    new_bytes(timing, b"", 0o600)
    with stdout.open("xb") as out, stderr.open("xb") as err:
        result = subprocess.run(["/usr/bin/time", "-v", "-o", str(timing), *argv],
                                cwd=REPO, env=env, stdout=out, stderr=err, check=False)
    new_bytes(Path(str(stem) + ".exit"), f"{result.returncode}\n".encode())
    for p in (stdout, stderr, timing):
        p.chmod(0o444)
    return {
        "argv": argv, "exit_code": result.returncode,
        "stdout_path": str(stdout), "stdout_sha256": sha(stdout),
        "stderr_path": str(stderr), "stderr_sha256": sha(stderr),
        "time_path": str(timing), "time_sha256": sha(timing),
        "started_utc": start, "finished_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
    }


def dependencies(depfile):
    text = depfile.read_text().replace("\\\n", "")
    first = next((s for s in text.splitlines() if s and not s.startswith("#")), "")
    require(": " in first, f"unrecognized actual dep-info: {depfile}")
    paths = {Path(s).resolve(strict=True) for s in shlex.split(first.split(": ", 1)[1])}
    require(paths and all(p.is_file() for p in paths), f"empty/nonfile dep-info: {depfile}")
    return paths


def compile_inventory(review, build_stdout):
    messages = [json.loads(line) for line in build_stdout.read_text().splitlines() if line.strip()]
    require(any(m.get("reason") == "build-finished" and m.get("success") is True
                for m in messages), "Cargo did not report successful completion")
    artifacts = [m for m in messages if m.get("reason") == "compiler-artifact"]
    require(artifacts, "Cargo compiler-artifact inventory missing")
    actual, depfiles, artifact_rows = set(), set(), []
    binary = None
    for item in artifacts:
        src = Path(item["target"]["src_path"]).resolve(strict=True)
        found = set()
        for name in item["filenames"]:
            path = Path(name)
            base = path.name
            if base.startswith("lib") and path.suffix in (".rlib", ".rmeta", ".so", ".a"):
                base = base[3:].rsplit(".", 1)[0]
            else:
                base = path.stem
            candidate = path.parent / (base + ".d")
            if candidate.is_file():
                found.add(candidate)
            if "custom-build" in item["target"]["kind"]:
                found.update(path.parent.glob("*.d"))
        if item["target"]["name"] == "metroflow" and "bin" in item["target"]["kind"]:
            binary = Path(item["executable"]).resolve(strict=True)
            found.add(TARGET / "release/metroflow.d")
        valid = {p.resolve(strict=True) for p in found if p.is_file() and src in dependencies(p)}
        require(valid, f"no emitted dep-info binds actual compiler target: {src}")
        for p in valid:
            depfiles.add(p)
            actual.update(dependencies(p))
        artifact_rows.append({
            "package_id": item["package_id"], "target": item["target"],
            "fresh": item["fresh"], "features": item["features"],
            "profile": item["profile"],
            "filenames": [{"path": n, "sha256": sha(n)} for n in item["filenames"]],
        })
    require(binary == TARGET / "release/metroflow", "wrong built control executable")
    require(GATE in actual and STRICT in actual, "actual build omitted q04_gate/shared strict_json")
    paths = actual | {Path(s) for s in review["compile_inputs"]}
    # Bind crate manifests/configs associated with every emitted dependency source.
    for p in actual:
        if REPO not in p.parents and TARGET not in p.parents:
            package = next((a for a in p.parents if (a / "Cargo.toml").is_file()), None)
            require(package is not None, f"unbound dependency manifest: {p}")
            for name in ("Cargo.toml", "Cargo.toml.orig", ".cargo-checksum.json", "build.rs"):
                if (package / name).is_file():
                    paths.add(package / name)
    inventory = {
        "schema": "metroflow-c09-actual-control-compile-inputs-v1",
        "files": [{"path": str(p), "sha256": sha(p)} for p in sorted(paths)],
        "actual_emitted_source_paths": [str(p) for p in sorted(actual)],
        "intended_source_and_config_paths": review["compile_inputs"],
        "emitted_dependency_files": [{"path": str(p), "sha256": sha(p)} for p in sorted(depfiles)],
        "compiler_artifacts": artifact_rows,
        "build_script_results": [m for m in messages if m.get("reason") == "build-script-executed"],
        "scope": "Actual non-sysroot dep-info plus intended Rust/workspace/config inputs; compiler/sysroot identity recorded separately.",
    }
    return inventory, binary


def admission_edits(scientific_sha):
    old_plan = (REPO / PRIOR_REL).read_bytes()
    require(PLAN.read_bytes() == old_plan, "current PLAN differs from preserved exact 1.2")
    plan = strict_load(REPO / PRIOR_REL)
    require(plan["version"] == "1.2.0" and plan["nodes"][3]["id"] == "Q04"
            and plan["nodes"][3]["status"] == "PLANNED", "unexpected prior plan")
    plan["version"] = "1.3.0"
    plan["nodes"][3]["status"] = "VERIFIED_SCOPED"
    plan.update(q04_prior_plan=PRIOR_REL, q04_prior_plan_sha256=PRIOR_SHA,
                q04_evidence=DEST_REL + "/SCIENTIFIC_GATE.json",
                q04_evidence_sha256=scientific_sha)
    old_gate = GATE.read_bytes()
    token = b'const SCIENTIFIC_SHA: &str = "";'
    require(old_gate.count(token) == 1, "scientific SHA is already bound or source changed")
    gate = old_gate.replace(token, f'const SCIENTIFIC_SHA: &str = "{scientific_sha}";'.encode())
    text = SSOT.read_text()
    title = "# MetroFlow QIM-KW 개발 정본 v1.2.0"
    sentence = "Q04 induced demand·성장 보정·장기 LUTI 및 Q05 frontend 통합은 PLANNED이다."
    require(text.count(title) == 1 and text.count(sentence) == 1, "SSOT narrow patch anchor changed")
    text = text.replace(title, "# MetroFlow QIM-KW 개발 정본 v1.3.0", 1)
    text = text.replace(sentence, "위 2026-12-03 판정 당시 Q04 induced demand·성장 보정·장기 LUTI 및 Q05 frontend 통합은 PLANNED였다.", 1)
    text += (
        "\n## Q04 과학적 범위 승인과 남은 행정 마감\n\n"
        f"{dt.datetime.now(ZoneInfo("Asia/Seoul")).date().isoformat()} (KST) PLAN 1.3.0은 동결된 v2 계약에 대한 native 과학 검증을 근거로 Q04를 "
        "VERIFIED_SCOPED로 승인한다. 범위는 synthetic 기준점의 성장·SERVICE 반응 보정과 여섯 민감도 경로, "
        "세 도시 각각 자신의 이전 상태를 사용하는 26회 갱신, 네 고정 인구 witness arm의 12회 갱신 및 "
        "사전 고정된 10–12회 창의 두 격자 induced-demand 효과, 선택된 경제 frontier의 실제 epoch 15→16, "
        "일곱 최종 물리 입력의 반복·격자·새 프로세스 재시작, 전체 느린 상태의 native epoch 13→14 재시작, "
        "보존된 모든 실제 시도의 자원 한계다. 기준점은 합성 모형 내부의 calibration이며 외부 관측 적합이나 "
        "전역 평형·고정점 수렴, 개인 정수 직업 배정의 증명이 아니다. v1의 실패와 v2의 사전 등록된 "
        "단일 병목 종료시각 변경은 별개로 보존한다.\n\n"
        f"과학적 권위는 \u0060{DEST_REL}/SCIENTIFIC_GATE.json\u0060 "
        f"(SHA-256 \u0060{scientific_sha}\u0060) 및 그 정확한 여덟 component 보고서다. "
        f"v2 계약 SHA-256은 \u0060{IDENTITY['contract_sha256']}\u0060이다. "
        "실제 native \u0060metroflow plan validate\u0060가 PLAN 승격과 입력 해시·실행 목록 불변성을 다시 검사한다. "
        "Q05는 PLANNED이며 release_accepted=false를 유지한다. R01–R10/C01–C10의 정확한 단계 push, "
        "source/raw 실제 복원 검증과 증명된 중복의 정리 및 외부 최종 seal은 별도 행정 마감이다. "
        "이 문단과 PLAN의 과학적 승인만으로 full_q04_completion을 선언하지 않으며, C10 최종 seal 전에는 "
        "publication_and_backup_pending=true, full_q04_completion=false다.\n"
    )
    return {
        GATE: gate,
        PLAN: (json.dumps(plan, ensure_ascii=False, indent=2, allow_nan=False) + "\n").encode(),
        SSOT: text.encode(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scientific-sha", required=True,
                        help="Exact SHA of the actual positive frozen native scientific receipt.")
    parser.add_argument("--reviewed-inputs-sha", required=True,
                        help="Exact SHA of the reviewed C09_REVIEWED_INPUTS.json.")
    args = parser.parse_args()
    pinned(REVIEW, args.reviewed_inputs_sha)
    review = strict_load(REVIEW)
    guard(review)
    pinned(REPO / PRIOR_REL, PRIOR_SHA)
    g = scientific(args.scientific_sha)
    edits = admission_edits(args.scientific_sha)
    require(TARGET.is_dir() and TARGET.resolve() == TARGET, "intended existing TARGET unavailable")
    for p in (ATTEMPT, BIN, REPO / DEST_REL, ADMISSION / "final_plan_validation.json",
              ADMISSION / "final_plan_provenance.json"):
        require(not os.path.lexists(p), f"output is not fresh; no retry/overwrite: {p}")
    # This prepared build uses the reviewed ordinary host configuration.
    for key, value in os.environ.items():
        if key.startswith(("CARGO_PROFILE_", "CARGO_TARGET_")) and key != "CARGO_TARGET_DIR":
            require(not value, f"unreviewed build override: {key}")
    for key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTDOCFLAGS",
                "CARGO_ENCODED_RUSTDOCFLAGS", "RUSTC", "RUSTC_WRAPPER",
                "RUSTC_WORKSPACE_WRAPPER", "RUSTUP_TOOLCHAIN", "CARGO_BUILD_TARGET",
                "CARGO_BUILD_RUSTFLAGS", "CARGO_BUILD_RUSTC", "CARGO_BUILD_RUSTC_WRAPPER",
                "CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER"):
        require(not os.environ.get(key), f"unreviewed compiler override: {key}")
    for key, default in (("CARGO_HOME", "/home/cosmosapjw/.cargo"),
                         ("RUSTUP_HOME", "/home/cosmosapjw/.rustup")):
        require(os.environ.get(key, default) == default, f"unreviewed config root: {key}")
    env = os.environ.copy()
    env.update(CARGO_BUILD_JOBS="2", CARGO_TARGET_DIR=str(TARGET))
    cargo, rustc = shutil.which("cargo"), shutil.which("rustc")
    require(cargo and rustc and Path("/usr/bin/time").is_file(), "required build/measurement tools missing")
    ATTEMPT.mkdir()
    try:
        new_json(ATTEMPT / "request.json", {
            "schema": "metroflow-c09-one-use-admission-request-v1",
            "helper_path": str(Path(__file__).resolve()), "helper_sha256": sha(__file__),
            "reviewed_inputs_path": str(REVIEW), "reviewed_inputs_sha256": args.reviewed_inputs_sha,
            "scientific_gate_path": str(SCI), "scientific_gate_sha256": args.scientific_sha,
            "target": str(TARGET), "administrative_only": True, "full_q04_completion": False,
        })
        originals = ATTEMPT / "originals"
        originals.mkdir()
        for path in edits:
            copy_exact(path, originals / path.name, review["guarded_files"][str(path)])
        toolchain = {}
        for label, argv in (("rustc", [rustc, "-vV"]), ("cargo", [cargo, "--version"]),
                            ("sysroot", [rustc, "--print", "sysroot"])):
            rec = run(argv, ATTEMPT / label, env)
            require(rec["exit_code"] == 0, f"{label} identity invocation failed")
            toolchain[label] = rec
        sysroot = Path(Path(toolchain["sysroot"]["stdout_path"]).read_text().strip())
        require(sysroot.is_absolute(), "compiler sysroot missing")
        toolchain["rustc_binary"] = {"path": str(sysroot / "bin/rustc"), "sha256": sha(sysroot / "bin/rustc")}
        toolchain["cargo_binary"] = {"path": str(sysroot / "bin/cargo"), "sha256": sha(sysroot / "bin/cargo")}
        guard(review)
        scientific(args.scientific_sha)
        destination = REPO / DEST_REL
        destination.mkdir()
        (destination / "entry_native").mkdir()
        copy_exact(SCI, destination / "SCIENTIFIC_GATE.json", args.scientific_sha)
        for name in COMPONENTS:
            copy_exact(SCI.parent / name, destination / name, g["component_reports"][name])
        overrides = {str(p): digest(data) for p, data in edits.items()}
        for path, data in edits.items():
            pinned(path, review["guarded_files"][str(path)])
            with path.open("wb") as stream:
                stream.write(data)
                stream.flush()
                os.fsync(stream.fileno())
            pinned(path, overrides[str(path)])
        new_json(ATTEMPT / "allowed_edits.json", {
            "before": {str(p): review["guarded_files"][str(p)] for p in edits},
            "after": overrides, "plan_delta": ["version", "nodes[3].status",
                "q04_prior_plan", "q04_prior_plan_sha256", "q04_evidence", "q04_evidence_sha256"],
            "gate_delta": "one empty SCIENTIFIC_SHA literal",
            "ssot_delta": "version title; Q03 historical tense; explicit scoped scientific admission with admin closure pending",
        })
        guard(review, overrides)
        build = run([cargo, "build", "--release", "--locked", "--offline", "--verbose",
                     "-p", "metroflow-control", "--bin", "metroflow", "--message-format=json"],
                    ATTEMPT / "control_build", env)
        require(build["exit_code"] == 0, "actual control release build failed; outputs preserved")
        guard(review, overrides)
        inventory, built = compile_inventory(review, Path(build["stdout_path"]))
        inventory["build_invocation"] = build
        inventory["toolchain"] = toolchain
        inventory_path = ATTEMPT / "source_inventory.json"
        new_json(inventory_path, inventory)
        BIN.mkdir()
        executable = BIN / "metroflow"
        copy_exact(built, executable, sha(built), 0o555)
        new_json(BIN / "binary_lock.json", {
            "executable_path": str(executable), "executable_sha256": sha(executable),
            "source_inventory_path": str(inventory_path), "source_inventory_sha256": sha(inventory_path),
            "scientific_gate_sha256": args.scientific_sha,
            "administrative_control_only": True, "original_scientific_validator_unchanged": IDENTITY["validator_sha256"],
        })
        native = run([str(executable), "plan", "validate", "--root", str(REPO)],
                     ATTEMPT / "native_plan", env, ADMISSION / "final_plan_validation.json")
        provenance = dict(native, executable_path=str(executable), executable_sha256=sha(executable),
                          plan_path=str(PLAN), plan_sha256=sha(PLAN),
                          scientific_gate_sha256=args.scientific_sha,
                          source_inventory_path=str(inventory_path), source_inventory_sha256=sha(inventory_path))
        new_json(ADMISSION / "final_plan_provenance.json", provenance)
        require(native["exit_code"] == 0, "native PLAN admission failed; actual result preserved")
        observed = strict_load(ADMISSION / "final_plan_validation.json")
        require(observed.get("version") == "1.3.0" and observed.get("status") == "ACTIVE_CONTRACT_VALIDATED"
                and observed.get("release_accepted") is False, "native result is not scoped PLAN1.3 admission")
        front_env = env.copy()
        front_env.update(PYTHONPATH=str(REPO / "frontend/src"), PYTHONNOUSERSITE="1",
                         PYTHONDONTWRITEBYTECODE="1")
        frontend = run([sys.executable, "-B", "-m", "metroflow.v1", "--bin-dir", str(BIN),
                        "plan", "validate", "--root", str(REPO)], ATTEMPT / "frontend_plan", front_env)
        require(frontend["exit_code"] == 0, "actual Python frontend forwarding failed")
        require(Path(native["stdout_path"]).read_bytes() == Path(frontend["stdout_path"]).read_bytes(),
                "actual native/frontend stdout differs")
        require(Path(native["stderr_path"]).read_bytes() == Path(frontend["stderr_path"]).read_bytes(),
                "actual native/frontend stderr differs")
        guard(review, overrides)
        scientific(args.scientific_sha)
        for row in inventory["files"]:
            pinned(Path(row["path"]), row["sha256"])
        new_json(ATTEMPT / "ADMISSION_COMPLETE.json", {
            "schema": "metroflow-c09-actual-plan-admission-v1",
            "scientific_gate_sha256": args.scientific_sha,
            "native_provenance_path": str(ADMISSION / "final_plan_provenance.json"),
            "native_provenance_sha256": sha(ADMISSION / "final_plan_provenance.json"),
            "frontend": frontend, "stdout_byte_equal": True, "stderr_byte_equal": True,
            "scientific_scope_admitted": True, "publication_and_backup_pending": True,
            "full_q04_completion": False, "new_physical_processes": 0,
        })
        print(json.dumps({"admission_complete": str(ATTEMPT / "ADMISSION_COMPLETE.json"),
                          "plan_provenance_sha256": sha(ADMISSION / "final_plan_provenance.json"),
                          "full_q04_completion": False}, ensure_ascii=False))
    except BaseException as exc:
        failure = ATTEMPT / "FAILED.json"
        if not failure.exists():
            new_json(failure, {"error_type": type(exc).__name__, "message": str(exc),
                              "full_q04_completion": False, "automatic_retry": False,
                              "preserved_source_edits_and_outputs_require_explicit_review": True})
        raise


if __name__ == "__main__":
    main()
