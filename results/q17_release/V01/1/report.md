# V01 1 FAIL

HDD 클린룸(`git archive HEAD` `d7aa5953...`, 빈 `target`)의 debug `cargo test --workspace --locked --no-fail-fast` 실행 결과 `1,532 passed, 1 failed, 22 ignored`로 실패 1건이 검출되었다.

- 실패 시험: `metroflow-control::q15_c03_restart_ledger::cache_sum_and_cache_set_tampering_rejected` (`crates/metroflow-control/tests/q15_c03_restart_ledger.rs:290`)
- 오류 내용: `[TOTALS_DIMENSION|ledger_totals|state_digests.totals] digest[0] totals.len()=2 != 7`
- 근본 원인: `C03`의 `q17_io::validate_day_receipt_q17`(`R03/3`, `D06_N03`)가 `totals.len() == 7`을 강제하는데, 구판 Q15 합성 테스트 픽스처(`q15_c03_restart_ledger.rs:266`)가 2원소 `totals: [10.0, 7.0]`을 전달하고 있었다.
- 제품 코드·30개 설치 실행기 변경 0바이트. 최초 원인 노드 `C03`을 `REOPEN`하고 픽스처를 수정한 뒤 `V01/2`에서 클린룸 전체 검증을 재실행한다.
