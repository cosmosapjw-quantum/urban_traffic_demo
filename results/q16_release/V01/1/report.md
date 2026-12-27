# V01 1 FAIL

## 요약

클린룸 `git archive HEAD`(`3d8d6c541850a15ea5bc930c4876844549147d75`) 전체 작업공간 debug 시험에서 2건이 실패해 `V01` 시도 1을 `FAIL`로 보존한다.

- **선행 상태**: `C10 2 PASS` (`3d8d6c541850a15ea5bc930c4876844549147d75`, 후보 `candidate.sha256` = `b0cf10a541e6c5ba87b50e057042a49eef5f1d5eb1baeec0681920124365f59a`, `199`항목)
- **통과된 사전 점검(이 시도에서 보존)**:
  - `C10/2` `NEG_A/B/C` 변조 검증(`git archive HEAD`): 3건 모두 기대 오류 문자열로 거부(`missing Q16 inventory file`, `changed Q16 evidence SHA-256`, `candidate.sha256 missing required active-attempt entry`).
  - Lean 4.36.0 클린룸 `lake build`, `leanchecker` 6모듈, `*CheckAxioms.lean` 6모듈 통과(`0 sorry`, 표준 공리만; `Q10=23, Q13=6, Q14=11, Q15=10, Q16=14`).
  - Headless Chrome CDP 4뷰포트(`1280x720`, `1920x1080`, `2560x1440`, `390x844`) × 2화면 × 3프레임(`900`/`43200`/`86400 s`): `24/24 PASS`, 콘솔·페이지 오류 `0`, 오버플로 `0`.
  - Git bundle(`492d1e06ae9098dee05d518e344a528a14f265bc2ddf1981e3c6e39c07306bed`, `874,776,567` B) 및 전체 트리 POSIX `ZIP-LINK`(`153cd29952bef4919bd200357054cc04d2756db9efce19f1345e458f1f2bb9b1`, `1,728,353,440` B, `14,261`항목=`14,153` regular + `102` exec + `6` symlink) 격리 복원 오차 `0`.
- **실행 명령**: `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=4` (debug, `git archive HEAD`, `exit=101`).
- **관찰 결과**: `passed=1435 failed=2 ignored=22`.

## 실패 상세 및 근본 원인

1. **`metroflow-control::q15_c09_reuse_falsify::driver_seal_accepts_valid_and_rejects_partial_truncated_wrong_input_and_forged_ledger`**
   - 위치: `crates/metroflow-control/tests/q15_c09_reuse_falsify.rs:66`
   - 오류: `"simulation receipt missing replica_scale"`
   - 근본 원인: `C03`(`A07`)에서 `validate_day_receipt`가 `replica_scale`, `vehicles.modes`, `cells.{mass,pending,entered,exited,speed}`, 완전한 `stuck_census` 스키마를 필수로 강화하고 `q15_c03_restart_ledger.rs`·`q15_c07_frames_and_outputs.rs`·`q15_gate.rs`를 `q15_gate.rs::SUPERSEDED_Q15_SOURCES`에 등재했으나, `q15_c09_reuse_falsify.rs`의 Q15 시기 최소 fixture(`valid_day()`) 갱신이 누락되었다(제품 코드 결함 아님; `C03`–`C09`에서 전체 workspace 시험 대신 개별 Q16 시험만 실행되어 미검출).

2. **`metroflow-control::q16_c09_release_gate::q16_dag_audit_and_host_path_tamper_fail_closed`**
   - 위치: `crates/metroflow-control/tests/q16_c09_release_gate.rs:235`
   - 오류: `assertion failed: q16_gate::validate(&s_hp, &p_hp, false).is_err()`
   - 근본 원인: 테스트가 `results/q16_release/C09/1/note.txt`에 호스트 경로를 주입했으나, `C09/3 PASS` 이후 `check_no_host_paths`는 활성 시도 디렉터리(`C09/3`)를 스캔하고 비활성 과거 `C09/1`을 스캔하지 않는다. 테스트가 `C09/1`을 하드코딩한 결함이다.

## 후속 조치

- `C09`를 `REOPEN`(`C09/4`)하여 위 두 테스트 파일과 `crates/metroflow-control/src/q15_gate.rs`(`SUPERSEDED_Q15_SOURCES`에 `q15_c09_reuse_falsify.rs` 1행 추가)만 최소 수정한다. 제품 물리·시뮬레이션·`metroflow-rust` 4개 산출물은 무변경이다.
- `C09/5 PASS` → `C10/3 PASS`(신규 `candidate.sha256` 봉인) → `V01/2` 클린룸 재실행 순서로 복구한다.
