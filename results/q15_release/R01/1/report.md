# R01 1 PASS

## 판정

- 질문과 범위: `q10_tdsp.rs`와 `q10_theory.rs`의 모든 시간 전진·폐쇄·FIFO·완화·재생 식의 binary64 정의역과 최초 비유한 발생 지점을 유도하고, 오버플로가 유한 최적 경로를 은폐하지 않는 판정 정리를 증명했다.
- 핵심 결과: `open_exact`가 `+inf`를 `NaN`으로 오염시키는 것이 FIFO 오판(`NaN > 1e308 == false`) 및 `forward_single_label` 유실의 직접 원인임을 정리 R01.1–R01.3으로 증명하고 독립 Rust 프로그램으로 검산했다(`old_cmp=false`, `new_cmp=true`, `new_non_fifo=true`).
- 반례: `B01` 유한 입력 `[1,1e308,59,1.5e308,1]` + 지연 `1e308`, 흡수 반례 `1e308 + 1.0 == 1e308`, 1 ULP 경계 `39600.next_down() -> bin 659`, Q14 `160.0 s`.
- 한계: 모든 합법 경로가 `f64::MAX`를 넘는 경우 임의 정밀도 대체 없이 명시적 범위 오류로 반환. 다음 준비 노드: `R03`(`R02` 완료 후).

## 재현

- 산출물: `results/q15_release/R01/1/arithmetic.md` (SHA-256 `435932ca11e4487ffc33d11adc696e9b13a4a34cf7651709cf42779242f1660a`)
- 독립 검산: `rustc --edition 2021` IEEE-754 검증 프로그램 실행(`rc=0`)
- 구현 대응: `C02`(`q10_theory.rs`, `q10_tdsp.rs`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|B01|1|dc66d26ccf8e2650a58e38174b6d9faa19a8b4ae2c4c59c80e9c01af61925a9b|red-api.json a9174543acdbf37c8c58c0c6f0067962db1bea9caf3dba672b425f30646c86aa|
