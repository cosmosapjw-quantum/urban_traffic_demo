# P01 1 FAIL

PR #46(`research/metroflow-q16-v155` `e0275c0bc7a50d1a796d5e2dc93ed3f20737c8d6` → `main`)의 필수 원격 CI(`product CI`, run `52170368258`)에서 1건의 시험 실패가 확인되었다.

- `python frontend tests`: `success` (job `161323852493`).
- `rust workspace tests`: `failure` (job `161323852691`, 1건 실패: `crates/metroflow-control/tests/q16_c09_release_gate.rs:485`, `q16_reproduced_baseline_verdicts_a08_and_min_sufficient_objects`).
  - 원인: `V03/1` 이후 저장소 `docs/qim/PLAN.json`이 `APPROVED`(`release_accepted: true`, `q16_approval_sha256` 포함) 상태로 전환되었으나, 시험 내부 `build_stage`의 `else` 분기가 스테이징 복사본의 `PLAN.json`을 `CANDIDATE_READY`로 초기화하지 않았다. 이후 `mutate_verdict_and_reseal`이 `candidate.sha256`만 재봉인하면서 `approval["candidate"] != pin` 검사에서 `"unexpected err: invalid Q16 approval record"`가 먼저 반환되었다.
- `ci gate`: `failure` (job `161327150269`).
- 조치: `C09`를 재개(`C09/6 REOPEN`)하고 `crates/metroflow-control/tests/q16_c09_release_gate.rs`의 스테이징 `PLAN.json` 초기화 및 위생 수정만 적용한다. 제품 코드(`src/`, `crates/metroflow-rust/`, `frontend/`, `tools/`, `formal/`)는 변경하지 않는다.
