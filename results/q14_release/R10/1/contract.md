# R10 시험 계약 동결 (MetroFlow Q14 · v1.5.3)

`R01–R09`의 모든 연구 명제와 구현·반증 계약을 `claims.tsv`로 통합 동결한다.

- **형식 증명 범위(Lean 4.36.0, `MetroflowQim.Q14`)**: `atomicRebuild` 오류 보존/성공 세대 전진, 캐시 `(digest, target)` 불일치 거부, 단일 반열린 구간 개방 함수 `openInterval`의 지연성·단조성·멱등성, 비동기 대기 순환 최초 이동 모순, 정수 비둘기집 순환 여유 존재성(`pigeonhole_list_sum`), 내부 정수 전장 이동 합계 불변성(`internal_transfer_preserves_clearance_sum`), 읽기 전용 관측 상태 불변성(`observe_preserves_state`), 버스 전용행 접기 보존(`busrow_fold_conserves`). `sorry` 및 사용자 정의 axiom 0건.
- **수기 증명 및 실측 검증 범위**: IEEE-754 binary64 비트 순서(`R02`), 비FIFO 포락선 탐색(`R03`), 다중 겹친 SCC 조건부 진척성 및 기아 부재(`R05`), `30,020`명 분모 `>= 98.5%` / `<= 0.5%` 신규 목표(`R06`), 연속 96프레임 및 UI 렌더링(`R07–R08`), 실측 자원·속도 예산(`R09`), 원격 재설치 및 단독 백업 복원(`V01–P03`).
- **언어 분리 원칙**: 계산·정규화·시뮬레이션·독립 검산·판정은 전부 Rust, 프런트엔드 표시/UI 시험만 Python 3.12 stdlib, 형식 증명만 Lean 4. `tests/q10_product_integration.rs` 내 인라인 Python 장부 연산은 `C07`에서 Rust로 이관한다.
- **동결 보존 대상**: `docs/v1/PLAN.json`, `scenarios/v1/release_matrix.json`, `artifacts/q13_route_certification/*`, `results/q13_route_certification/*`, `v1.5.0`–`v1.5.2` 태그, `metroflow_boundary.rs`, `v1_road.rs`, `atlas_fabric.rs`, `atlas_grow.rs`, 기존 Lean 3모듈(`Theorems`, `Q10Theorems`, `Q13`).
- **진입 게이트**: `R01–R10` 전원 `PASS` 확인 후 `C01`로 진입한다.
