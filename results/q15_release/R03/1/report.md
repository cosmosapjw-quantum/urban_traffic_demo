# R03 1 PASS

## 판정

- 질문과 범위: `SimpleCell` 및 `Walk` 도메인에서 `L <= b* <= U` 구간 건전성, 비유한 `env_path` 방어, 상태별(`Exact`, `Unresolved*`, `Unreachable`, 범위 오류 `Err`) 반환 계약, `Walk` 종료성 및 고정 회귀 기준값을 증명·정리했다.
- 핵심 결과: 정리 R03.1(`best_u = +inf` 초기화 후 유한 `replay_path == Ok(u)`로만 상한 갱신, `env_lb <= b*`, `safe_f = min(f_val, fv, top_f)`로 미탐색 분기 하한 유지), 정리 R03.2(`min_free_s > 0` 기반 Walk 길이 유계 및 덧셈 흡수 주의).
- 반례: `B01` `[1, 1e308, 59, 1.5e308, 1]` 비유한 `env_path`(`[0,1,4]`)가 유한 최적 `[0,2,1,4]`(`1e308`)를 은폐하지 않도록 방어, `SimpleCell` 경로 이력 상이 라벨 지배 금지, Q13 `54 s` 반례(`q13_bounds.rs`).
- 한계: `t >= 2^20 s` 또는 `h_free` 포화 시 휴리스틱은 `t - t0`로 보수적으로 강등된다. 다음 준비 노드: `R09`(`R06,R07,R08` 완료 후).

## 재현

- 산출물: `results/q15_release/R03/1/certification.md` (SHA-256 `8cc73cb35b7b332c49cb0fbffcb69ec3317aca31edbc2f0f81a4dc67730b6076`)
- 구현 대응: `C02`(`q10_tdsp.rs`), `C04`(`tests/q15_independent_oracle.rs`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|R01|1|15fa3b685f152f6589574f706baab8782007b4281f63de345a9b1c18e52f44d3|arithmetic.md 435932ca11e4487ffc33d11adc696e9b13a4a34cf7651709cf42779242f1660a|
|R02|1|17e08da7187f88feb43c3c8b9680b3c498d458c146e0e4adb1e31d75c1a4b5ab|identity.md 88c15646524e98083a14e2a2e5298fc43c553ef3fad5d970543f40afa390c71f|
