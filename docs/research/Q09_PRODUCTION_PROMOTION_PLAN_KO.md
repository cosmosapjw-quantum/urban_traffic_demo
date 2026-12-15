# MetroFlow Q09 프로덕션 차단 요인 해소 및 v1.5.0 승격 최종 연구계획

## 1. 승인된 거버넌스 결정 (`UGD-1`..`UGD-4`) 및 불변 경계

- **단일 메타인지 판정**: `Q09_METHOD_PILOT=PASS` (`META_RECURSION_BLOCKED`)
- **`UGD-1` (Option A)**: 기존 v2.0 생성기(`atlas_fabric.rs`, `atlas_grow.rs`) 해시를 바이트 불변으로 보존하고, `atlas_fabric_prod.rs`에서 v2 `plan_row` 개수 규칙을 유지한 채 109개 도시 LOTO 방사 대역 토지이용·타일 사전확률 보정(`[0.85, 1.25]` 목표)과 Rule 8 잔여 1회(2/2) 무방향 세장비 수리를 수행한다.
- **`UGD-2` (Option A)**: 외부 데이터 학습 0건을 유지하며, 이진 CFL 사건 분할(`cfl=dyadic`)로 4-도시×4-격자 15/15 수렴을 달성하고, 인과적 저장량 인지 감쇠 우회(`route_spillback=causal`) + 반사실 단일 운전자 Wardrop 후회 식별 및 전용 버스 차로(`transit_row=dedicated`)로 폐쇄 교착을 해소한다.
- **`UGD-3` (Option A)**: 기존 `docs/qim/PLAN.json` v1.4.0(`2281f749...`)을 `artifacts/q09_production_release_20261213/PLAN_1_4.json`에 불변 스냅샷 보존하고, 호스트 절대경로 0건의 저장소 상대경로·SHA-256 결합 `PLAN v1.5.0`(`q09_gate.rs`)으로 단독 체크아웃 `metroflow plan validate --root .` 종료코드 `0`을 달성한다.
- **`UGD-4` (Option C)**: 9건 차단 요인(`B01`..`B09`, Lean 4.36.0 5/5 무-`sorry` 형식 증명 및 `0.625 s` 단일 스레드 `< 600 s` 포함) 전부 해소 및 최대 5회 수렴적 적대적 감사에서 Class-A `0`건 · Class-B `0`건 수렴 시 `release_accepted=true` 전환, `main` fast-forward 병합 및 `v1.5.0` 태그를 발행한다.

## 2. 10-노드 위상 실행 DAG (`N01` → `N10`)

| 노드 | 선행 | 해소 대상 | 정량 합격 기준 |
| --- | --- | --- | --- |
| `N01_PLAN_DAG` | 없음 | 준비 | `PLAN_1_4.json` SHA 일치, 비순환 10-노드 DAG 및 9/9 차단 매핑 시험 통과 |
| `N02_PERF_FAST600` | `N01` | `B08` | 비트 동등 `state_digests`, `0.625 s` 단일 스레드 중앙값 `< 600 s`, `< 4 GiB`, `t1==t8`, `43,200 s` 재개 동등 |
| `N03_CFL_4GRID` | `N01` | `B02` | `cfl=dyadic` 4-도시×4-격자 `15/15` 통과, FIFO/음재고/보존 위반 `0` |
| `N04_ROUTE_STORAGE` | `N01` | `B05` | 3-격자 `locked_end=0`, 수렴 통과, 고정 대비 외출 비용 단축, Wardrop 후회 식별 및 감소 |
| `N05_SERVICE_ROW` | `N01` | `B06` | `s65-197` 폐쇄 하 `feeder_2160` 전용 버스 차로: `unreachable=0`, `locked_end=0`, 완료율 `>= 98.5%`, 중단 `<= 0.5%`, 잔차 `0` |
| `N06_LEAN4_PROOFS` | `N02,N03,N04` | `B07` | 오프라인 Lean 4.36.0 `5/5` 정리 무-`sorry` 빌드 및 공리 검사 통과, Rust 속성 `14,400/14,400` 통과 |
| `N07_MORPH_LOTO_V21` | `N01` | `B04` | 109도시×2시드 LOTO 5가족 밀도 중앙값 `[0.85, 1.25]`, `gridiron` 세장비 CI95 상한 `< 1.0`, 타 가족 비회귀, 소면적 `0` |
| `N08_PORTABLE_PLAN_V15` | `N02..N07` | `B01,B03` | `metroflow plan validate --root .` 종료코드 `0`, 활성 경로 내 호스트 절대경로 0건, 과거 게이트 불변 |
| `N09_CLEANROOM_PACKAGE` | `N08` | `B09` | `-D warnings` 0 경고, PyO3 확장 빌드·임포트 통과, 표준 라이브러리 전용 프런트엔드 통과 |
| `N10_ADVERSARIAL_RELEASE_GATE` | `N09` | 승격 | 최대 5회 적대적 감사 루프 Class-A `0`·Class-B `0` 수렴 → `release_accepted=true`, `main` 병합, `v1.5.0` 태그 |
