# C09 2 REOPEN

- 사유: `C10/1 FAIL`에서 `crates/metroflow-control/src/q16_gate.rs`의 3가지 검증 결함이 확인되어 최초 소유 노드 `C09`를 재개방한다.
  1. `B01`~`B03` 비-`NODE` 이슈 JSON의 `"verdict": "REPRODUCED"` 허용(`NODE.json` 및 `C01`~`P03`는 `"PASS"` 강제 유지).
  2. `check_live_q16_defects` `A08` 게스트 중복 계상 제거 검증식 정정(`dedup == 155.0 / 180.0`, `naive == 0.775`).
  3. `check_raw_artifacts` `J01` `min_sufficient_masks` 객체 배열 형식(`len == 1 && a[0]["mask"] == 32`) 지원.
- 다음 조치: 회귀 시험 추가(RED/GREEN), `q16_gate.rs` 최소 수정, 정규 stripped RC 재빌드(솔버 바이너리 4종 바이트 불변 확인), `metroflow` 호출 구간(`product-integration`, `live_replay`) 재실행 후 `C09/3 PASS` 기록.
