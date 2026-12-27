# C09 6 REOPEN

`P01/1 FAIL`(PR #46, `product CI` run `52170368258`)에서 확인된 테스트 스테이징 결함을 수리하기 위해 `C09`를 재개한다.

- 무효화 범위: `C09`, `C10`, `V01`, `V02`, `V03`, `P01`, `P02`, `P03`.
- 최소 1파일 수정(제품·솔버·프런트엔드 코드 무변경, 27항목 RC 바이트 불변 예정):
  1. `crates/metroflow-control/tests/q16_c09_release_gate.rs`: `build_stage`의 `else` 분기에서 스테이징 복사본 `docs/qim/PLAN.json`을 `release_accepted=false`, `production_release_status="CANDIDATE_READY"`로 재설정하고 `q16_approval_sha256`을 제거하며, `repro_minsuff` 덮어쓰기 전에 기존 `PLAN.json`을 `remove_file`한다.
- 후속 계획: 동일 `HEAD` 클린룸에서 정규 stripped RC 재빌드(기존 `C09/5` 27항목 `5ecec4fe...` 및 양 `.tar.zst` 바이트 일치 검증) → `C09/7 PASS` → `C10/4 PASS` → `V01/3 PASS` → `V02/2 PASS` → `V03/2 PASS`(`APPROVED` 상태 로컬 `q16_c09_release_gate` 선검증 필수) → PR #46 CI 재통과 및 병합.
