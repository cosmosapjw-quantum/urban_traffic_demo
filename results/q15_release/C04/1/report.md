# C04 1 PASS

## 판정

- 질문과 범위: `CertifiedTdspGraph`의 완화·하한·`replay_path`·점수화 코드를 전혀 재사용하지 않는 독립 완전열거 오라클(`q15_independent_oracle.rs`)을 작성하고, 무작위 비-FIFO 그래프 40건(`SimpleCell`/`Walk` 최적값 및 저예산 건전 구간 `[L, U]`), Q13 54초/76.5초 및 Q14 62초/160초/200초 폐쇄 증인, `1t == 8t` 스레드 결정성, `TripRestart` JSON 왕복, 기존 Q13/Q14 회귀 시험 및 `q14_review.rs` API 결함 4건을 debug·release 양쪽에서 검증했다.
- 핵심 결과:
  - debug·release 양쪽 6개 스위트 전건 통과(각 profile 22 passed, 0 failed; `q14_review.rs`의 프레임 감사 3건은 `C07`에서 검증하도록 필터).
  - `q14_review.rs` 원본(`347ed88029332b51960b5dae9e99a37f123b95ed109d67d2e9fe8368d267507f`) 변경 없음; 4개 API 결함(`overflow_must_not_hide_a_finite_better_path`, `public_replay_matches_compiled_on_unsorted_turns`, `public_replay_rejects_bad_start_without_panic`, `restart_must_bind_original_domain`) 모두 debug·release 통과.
  - `q15_independent_oracle.rs`의 초기 `g14` 기대값 `103.0`은 폐쇄 `[61, 200)`가 출구 시각 `103.0`까지 차단하므로 독립 완전열거값 `200.0`(`[61, 160)` 시 `160.0`, 폐쇄 제거 시 `62.0`)이 참값임을 확인해 시험 기대값을 교정했다.
- 다음 준비 노드: `C05, C07`.

## 재현

- 산출물: `results/q15_release/C04/1/oracle.tsv` (`6ef9c9db1d29e25bac224d8e2973803629e616cccec6e2bdede5b4ac8e95a995`)
- 시험 소스: `crates/metroflow-control/tests/q14_review.rs` (`347ed88029332b51960b5dae9e99a37f123b95ed109d67d2e9fe8368d267507f`), `crates/metroflow-control/tests/q15_independent_oracle.rs` (`e264ae9be28df62ed394483b23ef42ec87c16b779ede2c3826a29aef3738dbdf`)
- 실행 명령: `CARGO_TARGET_DIR=$SHM_TARGET cargo test --offline --locked [--release] -p metroflow-control --test {q15_independent_oracle,q13_bounds,q13_input,q13_oracle,metroflow_q14_audit,q14_review} -- --test-threads=1`

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|C02|2|555dec56722a659d1da96dfec5cc50516289a6611784394f0cff815bc2a8eb27|q10_theory.rs / q10_tdsp.rs overflow fix|
|C03|1|a62f1c6d9b16f207173228f66f7110a8898ae22ad2e3185c355a602c8ba9bb7b|q10_theory.rs / q10_tdsp.rs replay & TripRestart seal|
