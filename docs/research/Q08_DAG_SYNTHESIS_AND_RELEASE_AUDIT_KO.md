# MetroFlow Q08 16-노드 DAG 종합 보고 및 프로덕션 릴리스 적대적 감사

## 1. 최종 프로덕션 릴리스 판정

- **프로덕션 무제한 릴리스 판정**: **`NO_GO_HOLD`** (`release_accepted: false`)
- **연구 수렴 DAG 범위 판정**: **`VERIFIED_SCOPED_16_OF_16`** (`docs/qim/PLAN.json` v1.4.0 정본은 `FAILED` / 미승인 불변 보존)
- **수렴적 적대적 감사 루프**: 최대 5회 상한 내 Round 1 자동 감사(6건 `null` 스키마 키 불일치) + 독립 읽기 전용 감사 서브에이전트(`DAG Production Release Auditor`: `SYNTH` 5건 `null`, 문서 `ROUTE` 승객 수치 오기, `PACKAGE` 시나리오 혼재, `PROOF` `R08`/`R10_D` 범위·전이 강화, `SHA256SUMS`/`replay.sh` 누락) 지적 사항을 전수 수정하여 Round 2에서 **Class-A = 0건**으로 수렴 완료(`results/q08_dag_closeout_20261213/AUDIT/convergence_loop.json`), **Class-B(보존 대상 과학적 음성 결과 및 UGD-1~4 거버넌스 차단) = 9건**을 왜곡·승격 없이 명시 기록(`AUDIT/release_verdict.json`).
- **경계 원칙**: 10만 명 합성 도시의 단일 실험은 실제 도시의 경험적 타당성을 확정하지 않는다. 동일 수요 하 다른 정책을 성공 사례로 치환하지 않는다.

## 2. 수송 보존 장부 우선 요약 (차량 ≠ 승객)

(`SERVICE orig_2160`의 `82,446 - 82,432 = 14`대는 24:00 시점 비교착 운행 중 버스 `on_road_end=14`이며 보존 잔차는 0이다.)

| 실험 / 군 | 차량 제공 / 완료 / 종료교착 | 승객 요청 / 완료 / 접근불가 / 미완료 | 보존 잔차 |
| --- | --- | --- | --- |
| `s65-197` 고정 `anchors` (`GRID3`/`TRIP`) | 63,884 / 63,884 / 0 | 30,020 / 26,718 / 2,440 / 862 | 0 |
| `ROUTE` `enroute_off` (`0.3125 s`) | 43,432 / 15,380 / 13,699 | 30,020 / 2,391 / 2,440 / 25,189 | 0 |
| `ROUTE` `enroute_on` (`0.3125 s`) | 34,250 / 5,377 / 16,758 | 30,020 / 1,208 / 2,440 / 26,372 | 0 |
| `SERVICE` `orig_2160` (`1.25 s`, `on_road_end=14`) | 82,446 / 82,432 / 0 | 30,020 / 27,580 / 2,440 / 0 | 0 |
| `SERVICE` `feeder_540` (`1.25 s`) | 61,238 / 61,238 / 0 | 30,020 / 21,293 / 557 / 8,170 | 0 |
| `SERVICE` `feeder_2160` (`1.25 s`) | 54,633 / 26,604 / 11,102 | 30,020 / 4,813 / 0 / 25,207 | 0 |
| `LUTI` `river_weekday_s17` `prior_denied` E2 | 71,750 / 71,750 / 0 | 30,506 / 24,488 / 5,854 / 164 | 0 |

## 3. 16-노드 DAG 완료 매트릭스

| 노드 | 상태 | 핵심 실증 결과 | 산출물 |
| --- | --- | --- | --- |
| `BASE` | `VERIFIED_SCOPED` | 기존 `paired.json` 바이트 일치, `plan validate` rc=2 (Q04 원자료 누락) | `results/q08_clock_20261213/base_parity.json` |
| `CLOCK` | `VERIFIED_SCOPED` | 사건 분할(`events`)로 외곽 스텝 교착 해소; `anchors`는 조건부 이차 효과 | `results/q08_clock_20261213/clock_pairs.json` |
| `TRIP` | `VERIFIED_SCOPED` | 26,718 완료 / 2,440 접근불가 / 862 미완료 개인 여정 분리 | `results/q08_clock_20261213/transit_balance.json` |
| `LOCK` | `VERIFIED_SCOPED` | `control` 11,348 / `cell1233` 11,348 / `cell1281` 11,349 영구 저장 교착 목격자 | `results/q08_clock_20261213/lock_witness.json` |
| `GRID3` | `VERIFIED_SCOPED` | `1.25→0.625→0.3125 s` 인접 수렴 통과(63,884 완주, 0 교착) | `results/q08_clock_20261213/grid3.json` |
| `PERF` | `VERIFIED_SCOPED` | `event_fast` 비트 동등, `1.225x`/`1.253x` 가속(`0.625 s` 627.8 s > 600 s 목표) | `results/q08_perf_20261213/resume.json` |
| `ARCHIVE` | `BLOCKED_ON_UGD_3` | Q04 외부 원자료 1,671건 누락 기록, 정본 불변 | `results/q08_dag_closeout_20261213/ARCHIVE/missing_inputs.json` |
| `PORT` | `VERIFIED_SCOPED` | 294/294 외부 코퍼스·109도시 LOTO Rust 패리티(`<=1e-12`) | `results/q08_dag_closeout_20261213/PORT/fold_parity.json` |
| `ROUTE` | `FALSIFIED_HYPOTHESIS` | 유한 지평선 적응 우회가 대규모 교착(`13,699`/`16,758`) 유발 | `results/q08_dag_closeout_20261213/ROUTE/route_grid.json` |
| `SERVICE` | `FALSIFIED_HYPOTHESIS` | `orig_2160` 27,580 완주, `feeder_2160` 버스-도로 교착(`11,102`, 16.03%) | `results/q08_dag_closeout_20261213/SERVICE/service_arms.json` |
| `VALIDATE` | `BLOCKED_ON_UGD_2` | 4-격자 13/15 `FAILED` 보존, FIFO/음밀도/보존 위반 0, Wardrop `UNIDENTIFIED` | `results/q08_dag_closeout_20261213/VALIDATE/matrix15.json` |
| `PROOF` | `VERIFIED_SCOPED` | 11군 13,200회 속성 통과(10 Rust 커널 + R08 장부 참조) + 5 반례, Lean 4 `0/5` | `results/q08_dag_closeout_20261213/PROOF/property_results.json` |
| `SHAPE` | `BLOCKED_ON_UGD_1` | 109도시×2시드 LOTO 밀도 비 `1.403–2.313x`, `gridiron` 세장비 `1.981` 실패 | `results/q08_dag_closeout_20261213/SHAPE/folds.json` |
| `LUTI` | `VERIFIED_SCOPED` | 3-에포크 `1.25` vs `0.625 s` `eps_max=0.0`, 에포크-1 재현 비트 동등 | `results/q08_dag_closeout_20261213/LUTI/rank_margin.json` |
| `PACKAGE` | `BLOCKED_ON_UGD_4` | `-D warnings` 0 경고, 프런트엔드 표준라이브러리 전용, 단일 시나리오 288-샘플 표시 | `results/q08_dag_closeout_20261213/PACKAGE/reproduction.json` |
| `SYNTH` | `VERIFIED_SCOPED` | 16개 노드 SHA-256 결합 및 7대 과학 차원 판정 통합 | `results/q08_dag_closeout_20261213/SYNTH/claims.json` |

## 4. `NO_GO_HOLD` 핵심 차단 요인 (Class-B 9건) 및 향후 해제 조건

1. **거버넌스 의사결정 대기 (`UGD-1`~`UGD-4`)**: `BLK-T1-01` 형태학 수리 방향(`UGD-1`), `PLAN.json` v1.4.0 13/15 4-격자 판정 범위(`UGD-2`), Q04 1,671건 외부 원자료 아카이브(`UGD-3`), 공개 패키징·릴리스 동결(`UGD-4`).
2. **폐쇄 구간 혼재 교통 교착 (`ROUTE`, `SERVICE`)**: 유한 지평선 군집 우회(`13,699`/`16,758` 교착) 및 혼재 차로 고빈도 지선 버스(`11,102` 교착, 완료율 16.03%)는 전용 버스 차로·신호 우선·수요 분산 제어 없이 배포 불가.
3. **형식 증명·설계 속도 목표 (`PROOF`, `PERF`)**: S4 Lean 4 형식 정리 5건 모두 `UNVERIFIED_FORMAL_PROOF`이며 `0.625 s` 단일 스레드 중앙값(`627.8 s`)이 별도 `600 s` 설계 목표를 초과한다.

## 5. 다음에 반증할 한 문장

> `s65-197` [07:00, 10:00) 폐쇄 조건에서 `feeder_2160` 지선 10개 노선에 전용 버스 차로(또는 신호·진입 우선)를 부여하면 혼재 도로 교착(`locked_end = 11,102`)이 0으로 소멸하고 도달 가능 승객 완료율이 98.5% 이상으로 회복된다.
