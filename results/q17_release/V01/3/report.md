# V01 3 FAIL

HDD 클린룸(`git archive 79f71ad0`, `.git` 없는 수출 트리, 빈 `target`)의 debug `cargo test --workspace --locked --no-fail-fast` 실행에서 `q17_v02_regressions`의 2개 시험(`m09_disconnected_issue_route_returns_dag_invalid`, `m35_m36_perf_profile_python_used_and_missing_6p_clean_finish_rejected`)이 실패했다(`exit 101`).

- 원인: `crates/metroflow-control/tests/q17_v02_regressions.rs::stage_repo_copy`가 `.git` 없는 클린룸 수출 트리에서 `git -C "$1" archive --format=tar HEAD`를 호출했다(`fatal: not a git repository`).
- 추가 선제 발견: `reseal_file_in_candidate`가 스테이징된 `docs/qim/PLAN.json`을 `CANDIDATE_READY`로 초기화하지 않아 `V03` `APPROVED` 전환 후 CI에서 실패할 위험이 있었다.
- 제품 코드 및 30개 설치 실행기(`installed.sha256=3aafd829226c7269b1d6f5270a2ae4dfa96dcedf9f70829dff83f6c533db6b43`) 영향: 0바이트. 최초 원인 노드 `C01`만 `REOPEN`한다(`C03`·`C04`·`C05`·`C06` 유지).
