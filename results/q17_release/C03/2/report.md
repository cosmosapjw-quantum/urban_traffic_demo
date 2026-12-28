# C03 2 REOPEN

`V01/1` 클린룸 debug 워크스페이스 테스트에서 검출된 `q15_c03_restart_ledger::cache_sum_and_cache_set_tampering_rejected` 실패(`totals.len()=2 != 7`)의 최초 원인 노드다. `crates/metroflow-control/tests/q15_c03_restart_ledger.rs:266`의 합성 픽스처를 `R03/3`·`D06_N03` 규약에 맞는 7원소 `totals: [10.0, 7.0, 0.0, 0.0, 0.0, 0.0, 0.0]`로 수정하고 `C03/3 → C04/2 → C05/2 → C07/3 → C08/3 → C09/3 → C10/3`을 재검증한다.
