# Q09 프로덕션 릴리스 v1.5.0 종합 요약 (`N01–N10`)

- 대상 버전: `v1.5.0` (`docs/qim/PLAN.json`, 기존 `v1.4.0` 정본은 `artifacts/q09_production_release_20261213/PLAN_1_4.json`에 SHA-256 `2281f749...`으로 원형 보존).
- 거버넌스 결정: `UGD-1`~`UGD-4` 승인 완료, 외부 데이터 학습 `0`, `atlas_fabric.rs`(`82513ff8...`)·`atlas_grow.rs`(`caa5b646...`)·`q03_gate.rs`·`q04_gate.rs`·`q05_gate.rs` 바이트 무변경 유지.

## 9개 블로커 해소 매트릭스 (`B01–B09`)

| 블로커 | 담당 노드 | 핵심 수치 및 검증 결과 | 근거 파일 |
|---|---|---|---|
| `B01_PLAN_V1_4_0_FAILED` | `N08_PORTABLE_PLAN_V15` | `PLAN_1_4.json` 원형 보존 후 `v1.5.0` 승격, `q09_gate.rs` fail-closed 게이트 | `docs/qim/PLAN.json`, `artifacts/q09_production_release_20261213/Q09_PRODUCTION_RELEASE_GATE.json` |
| `B02_FOUR_GRID_13_OF_15` | `N03_CFL_4GRID` | opt-in `cfl=dyadic` 4도시 × 4격자 **15/15 통과**(`7,440,272` FIFO 검사 0 위반, 최대 299.83 s, 3.12 GiB) | `results/q09_production_release_20261213/N03_VALIDATE/matrix15_cfl_dyadic.json` |
| `B03_Q04_ARCHIVE_MISSING_1671` | `N08_PORTABLE_PLAN_V15` | 호스트 경로 0건, `HOME=/nonexistent_cleanroom_home` 격리 검증 `metroflow plan validate` 종료코드 `0` | `crates/metroflow-control/tests/q09_plan_v1_5_gate.rs` |
| `B04_MORPHOLOGY_BLK_T1_01` | `N07_MORPH_LOTO_V21` | `atlas_fabric_prod.rs` v2.1: 50/50 스윕 통과, 218/218 LOTO 8/8 게이트 통과(`estates` 밀도비 `1.1635`, `gridiron` 세장비 `1.1723` CI95 `[0.544, 0.768]`, `gm60` `1.8476 -> 1.6313`), 24h 플래그십 63,676/63,676 완주·반복/재개 비트 동일 | `results/q09_production_release_20261213/N07_SHAPE/{sweep_50_prod,loto_218_prod,flagship_prod_24h}.json` |
| `B05_ADAPTIVE_HERD_GRIDLOCK` | `N04_ROUTE_STORAGE` | opt-in `route_spillback=causal`: 3격자(`1.25/0.625/0.3125 s`) 교착 0, 미세화 통과, 63,884/63,884 전량 완주(미완료 0), 평균 외출 통행시간 고정 경로 대비 단축(`7,109.10 s` vs `7,133.56 s`), Wardrop 일방 후회 감소(`4,655.95 s < 4,667.50 s`) | `results/q09_production_release_20261213/N04_ROUTE/{route_spillback_grid,wardrop_regret}.json` |
| `B06_FEEDER_MIXED_TRAFFIC_GRIDLOCK` | `N05_SERVICE_ROW` | opt-in `transit_row=dedicated`: 1.25 s·0.625 s 대중교통 **100.00%**(`30,020/30,020`) 완주, 교착 0, 고립 0, 반복/43,200 s 재개 비트 동일 | `results/q09_production_release_20261213/N05_SERVICE/{dedicated_row_closure,hypothesis_ablation}.json` |
| `B07_FORMAL_PROOFS_0_OF_5` | `N06_LEAN4_PROOFS` | Lean 4.36.0 정리 19건(`5/5` S4 핵심 의무 포함, `sorry` 0, 표준 공리만 사용, `leanchecker` 통과) + 14,400/14,400 속성 시험 통과 | `formal/metroflow_qim_theorems/MetroflowQim/Theorems.lean`, `results/q09_production_release_20261213/N06_PROOF/{lean4_verification,property_results_v2}.json` |
| `B08_PERF_600S_TARGET_FINE` | `N02_PERF_FAST600` | 단일 스레드 1.25 s `320.535 s`, 0.625 s `324.399 s`(< 600 s 목표 전원 충족, 교차 피크 RSS `173 MB`, 43,200 s 재개 피크 `190.1 MB`), 43,200 s 재개 및 `t1 vs t8` 비트 동일 | `results/q09_production_release_20261213/N02_PERF/{perf_600s,clock_flagship_parity}.json` |
| `B09_PUBLIC_PACKAGING_UGD4` | `N09_CLEANROOM_PACKAGE` | `-D warnings` 워크스페이스·PyO3 `cdylib` 빌드, 격리 `python3 -S` 임포트(25 심볼 + `metroflow_frontend`), 프론트엔드 44시험 통과·과학 모듈 임포트 0건 | `results/q09_production_release_20261213/N09_PACKAGE/cleanroom_smoke.json` |

## 범위 한계와 과학적 규율

- 기존 초기 8시간 수용 판정(`acceptance_status: "FAILED"`)과 개정 범위(`amended_acceptance_status: "VERIFIED_SCOPED"`)는 변경하지 않고 `v1.5.0` 정본에 그대로 유지한다.
- 10만 명 합성 도시의 검증 통과가 실제 도시의 경험적 외적 타당성을 자동 확정하지 않으며, 모든 물리 확장은 명시적 opt-in 스펙(`cfl=dyadic`, `route_spillback=causal`, `transit_row=dedicated`, `fabric-prod-*`)으로 기본 경로와 분리되어 있다.
