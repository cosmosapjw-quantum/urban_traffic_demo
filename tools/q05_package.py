#!/usr/bin/env python3
"""Assemble already verified native data and captured media; no traffic computation."""
import argparse
import datetime
import hashlib
import itertools
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import zipfile

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def read(path):
    return json.loads(path.read_text())

def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("x") as stream:
        json.dump(value, stream, ensure_ascii=False, allow_nan=False, indent=2)
        stream.write("\n")

def copy(source, destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    if destination.exists():
        raise FileExistsError(destination)
    shutil.copy2(source, destination)
    assert digest(source) == digest(destination)

def output(command, cwd=None):
    return subprocess.check_output(command, cwd=cwd, text=True).strip()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    repo, package = args.repo.resolve(), args.destination.resolve()
    artifacts = repo / "artifacts/q05_integration_20261205"
    assert not package.exists(), "package directory must be new"
    archive = package.with_suffix(".zip")
    assert not archive.exists(), "archive must be new"
    comparison = read(artifacts / "comparison.json")
    native = read(artifacts / "native_validation.json")
    browser = read(artifacts / "browser/browser_validation.json")
    media = read(artifacts / "media_verification.json")
    assert comparison["status"] == "VERIFIED_MATCHED_PAIR"
    assert native["status"] == "VERIFIED" and native["restart_parity"]
    assert browser["status"] == "VERIFIED_NATIVE_PRESENTATION" and browser["frames"] == 288
    assert media["status"] == "VERIFIED" and media["decoder_exit"] == 0
    source_head = output(["git", "rev-parse", "HEAD"], repo)
    subprocess.run(["git", "diff", "--quiet", "HEAD", "--", "crates", "frontend", "tools",
                    "docs/qim/q05_integration"], cwd=repo, check=True)
    package.mkdir(parents=True)
    copy(artifacts / "visual/demo.mp4", package / "visual/demo.mp4")
    for name in ["overview.png", "congestion.png", "late.png"]:
        copy(artifacts / "browser" / name, package / "visual" / name)
    copy(artifacts / "review.html", package / "review.html")
    copy(artifacts / "comparison.json", package / "data/summary.json")
    copy(repo / "tools/q05_reproduce.sh", package / "reproduce.sh")
    pinned = Path("/home/cosmosapjw/research_backups/metroflow_q05_integration_20261205/bin/metroflow-qim-run")
    control = Path("/home/cosmosapjw/metroflow_q05_replay_target_20261205/release/metroflow")
    copy(pinned, package / "bin/metroflow-qim-run")
    copy(control, package / "bin/metroflow")
    geometry, probes, input_bindings = {}, {}, {}
    native_files = []
    for arm in ["baseline", "detour"]:
        p = artifacts / "projection" / arm
        summary = read(p / "summary.json")
        spatial = read(p / "spatial.json")
        geometry[arm] = {key: spatial[key] for key in [
            "city_identity", "manifest_static_identity", "schedule_identity",
            "calendar_content_sha256", "sections", "links", "link_ids_sha256",
            "view_box", "overlay_link_ids", "overlay_geometry", "windows", "row_fields"]}
        probes[arm] = read(p / "route_probe.json")
        for name in ["summary.json", "projection.json"]:
            copy(p / name, package / "data" / arm / name)
        for name in ["day.json", "stream.jsonl", "trips.csv", "access_0.json", "time.txt", "exit.txt"]:
            copy(artifacts / "runs" / arm / name, package / "data" / arm / name)
        manifest = Path(summary["inputs"]["manifest"]["path"])
        if not manifest.is_absolute():
            manifest = repo / manifest
        mm = manifest.with_name("mm.json")
        city = Path(summary["inputs"]["city"]["path"])
        if not city.is_absolute():
            city = repo / city
        if arm == "baseline":
            copy(city, package / "inputs/base_city.json")
        for name, original in [("manifest.json", manifest), ("mm.json", mm)]:
            copy(original, package / "inputs" / arm / name)
        input_bindings[arm] = {
            "manifest": "inputs/" + arm + "/manifest.json",
            "multimodal": "inputs/" + arm + "/mm.json",
            "original_receipt_input_paths": summary["inputs"],
            "run_spec": summary["run_spec"],
            "final_state_sha256": summary["final_state_sha256"],
        }
        native_files.append((p / "timeseries.jsonl").open())
    try:
        with (package / "data/timeseries.jsonl").open("x") as target:
            rows = 0
            for pair in itertools.zip_longest(*native_files):
                assert all(line is not None for line in pair), "unequal native sample counts"
                for arm, line in zip(["baseline", "detour"], pair):
                    # Wrap the original native JSON bytes without numeric processing.
                    target.write('{"arm":"' + arm + '","observation":' + line.rstrip("\n") + '}\n')
                    rows += 1
            assert rows == 576
    finally:
        for stream in native_files:
            stream.close()
    write(package / "data/geometry.json", {"schema": "metroflow_q05_geometry_pair_v1", "arms": geometry})
    write(package / "data/route_probe.json", {"schema": "metroflow_q05_route_probe_pair_v1", "arms": probes})
    for source, name in [
        (artifacts / "native_validation.json", "native_validation.json"),
        (artifacts / "native_validation_execution.json", "native_validation_execution.json"),
        (artifacts / "browser/browser_validation.json", "browser_validation.json"),
        (artifacts / "media_verification.json", "media_verification.json"),
        (artifacts / "projector_negative_checks.json", "projector_negative_checks.json"),
        (artifacts / "native_validation_attempt1_failure.json", "observer_configuration_failure.json"),
    ]:
        copy(source, package / "validation" / name)
    for name in ["OBSERVABLES.md", "CONTRACT.md"]:
        copy(repo / "docs/qim/q05_integration" / name, package / "model" / name)
    copy(repo / "artifacts/qim_kw_routing_20261202/r3/manifests/CROSSING_DERIVATION.json",
         package / "model/CROSSING_DERIVATION.json")
    guide = (repo / "docs/qim/q05_integration/REVIEW_GUIDE_KO.md").read_text()
    result = ["", "## 이 패키지의 실제 실행 결과", "",
              "| 관측량 | H0 기준 | H1 우회로 |", "|---|---:|---:|"]
    for key, title in [
        ("population", "도시 인구"), ("vehicle_offered_total", "차량/차량-leg 수요"),
        ("vehicle_completed_total", "완료 차량/차량-leg"),
        ("person_requested_total", "사람 journey 요청"), ("person_completed_total", "완료 사람 journey"),
        ("person_unfinished_total", "완료되지 않은 사람 journey 요청"),
        ("departure_switches", "출발 경로 전환"),
        ("outward_mean_s", "출발→완료 outward 평균 (s)"),
        ("outward_p95_s", "출발→완료 outward p95 (s)"),
        ("outward_max_s", "출발→완료 outward 최대 (s)")]:
        a, b = (comparison["arms"][arm]["stats"][key] for arm in ["baseline", "detour"])
        render = lambda x: f"{x:,.3f}" if isinstance(x, float) else f"{x:,}"
        result.append(f"| {title} | {render(a)} | {render(b)} |")
    result += ["", "두 실행의 최종 canonical state, 28800 s anchor, 과학 필드와 전체 trip CSV는",
               "각각 이전 동일 입력 실행과 일치했다. 27000 s checkpoint를 별도 프로세스로",
               "28800 s까지 재개한 상태도 uninterrupted 실행과 일치했다.",
               "검증 원자료는 validation/native_validation.json에 있다.",
               "영상·브라우저·압축파일 검사는 이 과학적 비교와 별도로 기록했다.",
               "", "이번 비교에서 평균·p95 개선과 최대 통행시간 악화가 함께 나타난다.",
               "이를 모든 사람의 개선이나 Braess 역설의 입증으로 해석하지 않는다.", "",
               "## Source 및 실행 파일", "",
               f"- 완전한 재현 소스 commit: `{source_head}`.",
               "- 계산기 원본 commit: `fd2523c3783434dbf97959c9c96169f968f72687`.",
               "- 저장소: https://github.com/cosmosapjw-quantum/urban_traffic_demo",
               "- bin/에는 실제 사용한 Linux x86_64 Rust 실행 파일이 들어 있다.",
               "- manifest.json은 source tree, 개별 파일, 실행 파일과 입력의 SHA-256을 결속한다.",
               "- Cargo로 다시 빌드한 실행 파일은 다른 툴체인에서 byte SHA가 달라질 수 있다.",
               "  물리 결과의 동일성과 실행 파일의 byte 동일성은 별개의 검사다.",
               "- 소스 빌드: cargo build --locked --release -p metroflow-rust --bin metroflow-qim-run",
               "  및 cargo build --locked --release -p metroflow-control --bin metroflow.",
               ""]
    (package / "README.md").write_text(guide + "\n".join(result))
    files = {str(p.relative_to(package)): {"sha256": digest(p), "bytes": p.stat().st_size}
             for p in sorted(package.rglob("*")) if p.is_file()}
    city = read(package / "inputs/base_city.json")
    manifest = {
        "schema": "metroflow_v1_review_manifest_v1",
        "created_at_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "user_date": "2026-12-05 Asia/Seoul",
        "scope": "Q05 integrated native review; scoped completion, not final release acceptance",
        "release_accepted": False,
        "source": {"repository": "https://github.com/cosmosapjw-quantum/urban_traffic_demo",
                   "commit_sha": source_head, "tree_sha": output(["git", "rev-parse", "HEAD^{tree}"], repo),
                   "native_producer_commit": "fd2523c3783434dbf97959c9c96169f968f72687"},
        "runtime": {"platform": platform.platform(), "machine": platform.machine(),
                    "python": platform.python_version(), "rustc": output(["rustc", "-V"]),
                    "cargo": output(["cargo", "-V"]), "node": output(["node", "--version"]),
                    "chrome": output(["/usr/bin/google-chrome", "--version"]),
                    "logical_cpus": os.cpu_count(), "native_threads_per_arm": 1,
                    "independent_arms_run_concurrently": 2, "solver_parallel_speedup_claimed": False,
                    "per_run_wall_limit_s": 7200, "per_run_address_space_limit_bytes": 8589934592},
        "simulation": {"population": 103000, "seed": city["landscape"]["seed"],
                       "base_city": "inputs/base_city.json", "horizon_s": 86400, "step_s": 5,
                       "observation_interval_s": 300, "frames_per_arm": 288,
                       "first_observation_s": 300, "last_observation_s": 86400,
                       "information_refresh_s": 60, "enroute_rerouting": False,
                       "capacity_window": geometry["baseline"]["windows"],
                       "arms": input_bindings},
        "video": {"path": "visual/demo.mp4", "duration_s": media["duration_s"],
                  "video_fps": 24, "video_frames": media["frames"], "width": media["width"],
                  "height": media["height"], "physical_seconds_per_video_second": 1200,
                  "video_frames_per_native_sample": 6,
                  "animation": "sample-and-hold of captured existing SVG; no state/trajectory interpolation"},
        "unobserved": {"mean_speed_m_s": None, "instantaneous_reference_route_cost_s": None,
                       "new_time_step_refinement": False, "bridge_polyline": False},
        "data": {"timeseries_rows": rows, "timeseries_layout": "arm plus unchanged native observation object",
                 "geometry": "data/geometry.json", "route_probes": "data/route_probe.json",
                 "raw_native_receipts": ["data/baseline/day.json", "data/detour/day.json"],
                 "summary_is_native_output": True, "physics_computed_in_python": False},
        "screenshots": browser["screenshots"],
        "validation": {"native": "validation/native_validation.json",
                       "browser": "validation/browser_validation.json", "media": "validation/media_verification.json"},
        "files": files, "self_hash_policy": "manifest.json is excluded from its own files map; its hash is in the external package receipt",
    }
    write(package / "manifest.json", manifest)
    with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for p in sorted(package.rglob("*")):
            if p.is_file():
                z.write(p, str(p.relative_to(package.parent)))
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None
        assert len(z.namelist()) == len(files) + 1
        for rel, entry in files.items():
            b = z.read(package.name + "/" + rel)
            assert len(b) == entry["bytes"] and hashlib.sha256(b).hexdigest() == entry["sha256"], rel
        assert z.read(package.name + "/manifest.json") == (package / "manifest.json").read_bytes()
    receipt = {"schema": "metroflow_q05_package_verification_v1", "status": "VERIFIED",
               "zip_test_exit": 0, "zip_test_method": "Python zipfile.testzip CRC pass plus every payload SHA256",
               "manifest_hashes_verified": True, "payload_files": len(files), "archive_entries": len(files) + 1,
               "archive": str(archive), "archive_bytes": archive.stat().st_size, "archive_sha256": digest(archive),
               "manifest_sha256": digest(package / "manifest.json"), "source_commit": source_head,
               "verification_scope": "all archived payload bytes, CRC, manifest bytes and exact member inventory"}
    write(artifacts / "package_verification.json", receipt)
    print(json.dumps(receipt, indent=2))

if __name__ == "__main__":
    main()
