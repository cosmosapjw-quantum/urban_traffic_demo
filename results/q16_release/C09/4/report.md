# C09 4 REOPEN

`V01/1 FAIL`(`5d9ef4ea31c55f7575ba640c9c2f43b55c1d6b5b`)의 클린룸 전체 작업공간 debug 시험에서 확인된 2건의 실패를 수리하기 위해 `C09`를 재개한다.

- 무효화 범위: `C09`, `C10`, `V01`, `V02`, `V03`, `P01`, `P02`, `P03`.
- 최소 3파일 수정(시뮬레이션 물리·솔버·프런트엔드 로직 무변경):
  1. `crates/metroflow-control/tests/q15_c09_reuse_falsify.rs`: `valid_day()` fixture를 Q16 `C03`(`A07`) 필수 스키마(`admission`, `replica_scale`, `vehicles.modes`, `cells.{mass,pending,entered,exited,speed}`, 3차종 `ledger`/`road_ledger_by_class`, 완전한 `stuck_census`)로 갱신(검증 조건 완화 없음).
  2. `crates/metroflow-control/src/q15_gate.rs`: `SUPERSEDED_Q15_SOURCES`에 `"crates/metroflow-control/tests/q15_c09_reuse_falsify.rs"` 1행 추가(`q15_c03_restart_ledger.rs`, `q15_c07_frames_and_outputs.rs`, `q15_gate.rs`와 동일 패턴).
  3. `crates/metroflow-control/tests/q16_c09_release_gate.rs`: `q16_dag_audit_and_host_path_tamper_fail_closed`에서 하드코딩된 비활성 `C09/1` 대신 `events.tsv`의 활성 `C09` PASS 시도를 동적으로 조회하도록 수정.
- 후속 계획: 본 커밋 기준 정규 stripped RC를 재빌드(`metroflow-rust` 4종 바이트 불변 확인)하여 `C09/5 PASS` → `C10/3 PASS`(비순환 `candidate.sha256` 재봉인) → `V01/2` 클린룸 전체 재시험으로 복구한다.
