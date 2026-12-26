# C03 2 REOPEN

- 사유: `V01 1 FAIL`에서 기존 회귀 시험 `crates/metroflow-control/tests/q13_budget.rs:135-137`(`restart_discards_old_bounds_and_threads_preserve_rows`)가 `C03`의 `TripRestart::compute_seal` 과잉 봉인 때문에 실패했다.
- 이론 정합성 확인: `results/q15_release/R02/1/identity.md` §1.1(정리 R02.1)은 이미 불변 튜플 `Q = (schema, input_digest, graph_digest, trip_id, start, target, offer_bits, domain, previous_budget, interrupted_status)`로 정의되어 있어 `R02` 변경은 필요 없다.
- 무효화 영향 범위(`check impact C03`): `C03 C04 C05 C06 C07 C08 C09 C10 V01 V02 V03 P01 P02 P03`.
- 계획된 수리: `crates/metroflow-control/src/q10_tdsp.rs`의 `TripRestart::compute_seal`에서 일시 경계 필드 8종을 제거해 `R02.1`의 `Q`와 정확히 일치시키고, `q13_budget.rs`(`dc7f0a89...`)는 무변경 유지하며 `q15_c03_restart_ledger.rs`에 경계 폐기 및 `Q` 단일 필드 변조 거부 시험을 추가한다.
