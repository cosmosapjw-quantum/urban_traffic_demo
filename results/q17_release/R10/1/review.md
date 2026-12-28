# R10/1 독립 이론 반증 검토 및 수용 규약 동결

## 1차 검토 결과 (HOLD: BLOCKER 5, MAJOR 6, MINOR 5) 및 교정 내역
독립 읽기 전용 검토자(`Q17 R10 Theory Reviewer`)가 `R01/1`–`R09/1` 및 `Q17.lean`을 코드·원자료와 대조해 제기한 결함을 모두 루트 노드 `REOPEN`(`R01`, `R03`, `R06` + REIN `artifact_delta` `delta_r10_theory_audit`)으로 처리하고 `R01/3`–`R09/2` 및 `Q17.lean`(`32122322bb0a69454cd817e0dfeccc368676440676fb2ebdc1e78f2919d6ca5a`)에 반영했다.

- **B1 (`R03/3`)**: `totals.len() == 7`(`v1_qim_road.rs:546` 실측 `[born, sink, birth_moment, exit_moment, source_wait, hold, inherited]`)로 고정. 길이 2 단축은 `TOTALS_DIMENSION`(`D06_N03`).
- **B2 (`R08/2`)**: `qim_anchor_settle`/`qim_mature_until`, `contested` 조건, `causal` 소스·`causal_road_rates`, 보류 승자 `ks` 제외 및 `wsum` 재계산(부당 `+wt/wsum` 크레딧 차단), 규칙별 래치(`unfired→held→released|expired_unfired`), 슬랩 내 `release_t` 사건 시계(`v1_qim_road.rs:2658-2674`), `0.625 s` 접두 `40191.875 s`(+`40191.25 s` 비교), 접두 확장 규칙을 전부 고정.
- **B3 (`R01/3`, `R10/1`)**: `reason_schema.tsv` 70/70 코드 통합, `preregister.tsv`에 `CASES.tsv` 89/89 전 행 + `M01..M36` 36/36 전 행(과거 공란 `M26..M30, M32, M33` 비공백 고정) 통합, `D08_N09`(`M33`+3시각 실측 `CENSUS_MISSING` 선행 vs 메타 감사기 `REASON_MISMATCH`) 정본화.
- **B4 (`R09/2`, `Q17.lean`)**: 비단조 반례를 `F={1,7}`(`1⊂7`, `6,5,3 ∉ F`, `minima.rs:219` 일치)로 교정, `witnesses.tsv`의 1비트 삭제 필요조건 표시, `feeder_2160` 스코프 한정, 실제 진입 귀속 의무, `|U|>20 → HOLD` 추가.
- **B5 (`R03/3`)**: `replica` 전체 엔진 의미론(`freight` 복제, `int_out` 승객 증대, 저장·용량 증대, `realization` `r=1` 강제, `systematic(amounts*m)`) 명시, `whole-footprint a.mass==1` 제한, 직렬화 `vehicles.on_road = Σ queue.len()` vs 내부 변수(`queue+pending`) 구별.
- **M1–M6 & m1–m5**: `claims.tsv`로 `Q17.lean` 22개 정리의 정확한 범위와 Rust 담당 범위를 1:1 분리; `R02/2` `verify` vs `verify-trace` 및 `D02_N15` 분리; `R01/3` `MUTATION_DUPLICATE` 선행·내외부 `rc` 분리; `R06/3` 7슬롯 `ABBAAB+6P`·`<digits><arm>`·4시각·군 내 결정성·RAM/디스크 예산; `R07/2` `ε_num=1e-11 m` 유도·시불변 `S_v`·고정 회전; `R04/2` 닫힌 `src_enter_active`; `R05/2` 외부 앵커 전단사·`M31`·중단 복구 FSM 완료.

## 사전 동결 수치 및 중단 조건
- 주 해제 목표: `40202 + 19.592083455756747 / 5 = 40205.91841669115 s`; 민감도: `40204, 40208, 40212 s`.
- `C08` 워커 상한 `12`(`--threads 1`), `wall <= 7200 s`, `RSS/VSZ <= 8 GiB`, `|U| > 20` 또는 `boundary_ambiguous_count > 0`이면 즉시 `HOLD`.
- `C10` 후보 슬롯: `pre-quiet >= 0.77`, `sample idle >= 0.75`, `wall < 600 s`, `RSS < 4 GiB`, Pythonless `PATH`.
- `NVMe /` 여유 `>= 200,000,000,000 B`, `q17_work` ext4 HDD 사용.
- Q16 회귀 `130` 결과는 강제하지 않으며, 새 합법 개입 표의 완전한 증인·반례가 곧 정당한 과학적 결과다.
- 이후 수용 규약 변경이 필요하면 반드시 `R10`부터 `REOPEN`한다.

## 2차 델타 재검토 반영 (`B-R10-1` 해소)
- 1차 델타 재검토에서 `R01/3`–`R09/2` 및 `Q17.lean`의 기존 B1–B5, M1–M6 전원 해소(`0 MAJOR`)가 확인되었고, `R10/1/preregister.tsv`의 `M01..M36` 스키마 매핑(`B-R10-1`)만 남았다.
- `extended_reason_codes.tsv`(Q16 레거시 전용 13개 코드)를 추가하고 `preregister.tsv`에 `legacy_q16_rc` / `legacy_q16_substr` 열을 분리해 **125/125 전 행(89 CASE + 36 MUTATION)**이 `R01/3/reason_schema.tsv ∪ extended_reason_codes.tsv`와 `(code, stage, field, rc)` 완전 일치함을 자동 검증했다.
- `C02`–`C07`로 이관된 소견(`m-d1` `road_totals` 직렬화 길이 고정, `m-d2` `S_v <= 1000 m && k <= 64` 런타임 단언, `m-d3` `trip_table.csv` 18열 확인)을 이행 항목으로 기록한다.
