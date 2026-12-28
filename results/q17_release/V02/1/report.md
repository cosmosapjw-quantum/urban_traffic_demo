# V02 1 FAIL

블라인드 읽기 전용 적대적 감사(`PASS`, `0 BLOCKER`, `0 MAJOR`, `8 MINOR`, `8 NIT`)와 독립 단일 파일 Rust 검산기 실행 결과, 사전 등록된 `R10/1/preregister.tsv` (`M01`–`M36`) 대조에서 `metroflow-control`의 구조화 오류 사유·원자료 재검증 공백 6건 및 보강 대상 `MINOR`/`NIT`가 확인되었다.

- `M06` (`q17_gate.rs`): 금지된 후보 항목(`is_forbidden_candidate_entry`)이 `field="candidate.sha256"`을 반환함(사전 기대 `artifacts.path`).
- `M09` (`q17_gate.rs::load_required_issues`): `ISSUES.tsv` 경로 연결성 검사가 없어 `DAG.tsv` 간선 누락(`C08->C09`)이 `DAG_INVALID` 대신 `CANDIDATE_MISMATCH`(`Q17-PARENTS`)로 보고됨.
- `M23` (`q17_gate.rs::validate`): 활성 `C09/service.tsv`의 `mixed_closure` 의미 검증(`SERVICE_GATE_FAILED`)이 누락됨.
- `M31` (`qim_exec_replay.rs`): `--pending-html` 없는 직접 `--render-html` 캐시 미스가 구조화 JSON `HTML_PENDING_REQUIRED|html_publish|view.html`을 stderr에 출력하지 않음.
- `M35`·`M36` (`q17_gate.rs::validate`): 활성 `C10/profile.json`의 `PURE_RUST_VIOLATION`, `CLEAN_FINISH_FAILED`(명시 `locked_end=0`/`on_road_end=0`) 및 활성 `C07`/`C08` 이중 격자 `J01` 원자료 재검증이 누락됨.
- 감사 `MINOR 1–4, 8`: `verify_mutations_semantic`의 `kind ∈ {POS, NEG}` 및 전역 패스 순서, 활성 `V02/mutations.tsv`의 125개 사전 등록 ID 대조, `verify_installed_manifest`의 개별 항목·설치 루트 재해시, `DAG.tsv`/`ISSUES.tsv`/`PLAN.json`/`PRIOR`/`approval.json` 링크 차단 및 `files.tsv` 행 대조, `V01/2` Lean 정리 수 표기(`83`/`Q17=16` -> 실제 `103`/`Q17=22`).

`crates/metroflow-rust/`, `frontend/`, `formal/` 변경 필요 없음(시뮬레이션 실행기 4종 바이트 불변). 독립 최초 원인 노드 `C01`과 `C05`를 각각 `REOPEN`한다.
