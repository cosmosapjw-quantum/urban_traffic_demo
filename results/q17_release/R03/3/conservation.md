# R03/3 시각별 보존식, `totals[7]`, 교착 순환 검사 순서

1. **원자 보존 (`whole-footprint`, `a.mass == 1`)**: 모든 관측 시각 `t_m` 및 셀 `c`에서 `entered - exited == mass`, `entered_m >= entered_{m-1}`, `exited_m >= exited_{m-1}` (Lean `r03_per_cell_conservation_sum`).
2. **차종별 중간 원장 (`INTERMEDIATE_LEDGER`)**: 모든 `t_m`에서 `ledger.len() == 3`, `offered_k >= exited_k >= 0`, `m`에 대해 비감소; 종단에서 `ledger[k][0] == vehicles.offered[k]`, `completed[k] <= ledger[k][1]`.
3. **`totals` 차원 및 값 (`v1_qim_road.rs:546` 실측)**:
   - 엔진 직렬화 `pub totals: [f64; 7]` = `[born, sink, birth_moment_in, exit_moment, source_wait, hold, inherited]`.
   - 모든 관측 시각 `t_m`에서 **`totals.len() == 7`** 필수! 길이 `!= 7`(예: `D06_N03` 길이 2)은 `TOTALS_DIMENSION`으로 거부.
   - `totals[0] == Σ ledger[k][0]`, `totals[1] == Σ ledger[k][1]`, `totals[2..7]` 모두 유한(`is_finite()`) 필수. 위반 시 `TOTALS_VALUE`(`D06_N09`).
   - `road_totals`는 2원소 이상 요약 배열(`[born, sink, ...]`, 실제 직렬화 길이 실측 확인 후 `C03`에서 일치 강제).
4. **완료 수 독립 검증 (`COMPLETION_MISMATCH`, `D06_N06`)**: `post_exit = exited - completed`만 쓰면 완료 1대 감소가 은폐됨(Lean `r03_post_exit_residual_masks_decrement`). 반드시 독립 여정 사건/`trip_table.csv`와 대조한다.
5. **교착 순환 검사 우선순위**:
   1) `cycles` 비공백이면서 `Σ cells.mass == 0` → **`CYCLE_ON_EMPTY_ROAD`** (`D06_N01`, 정점 중복/간선 검사보다 엄격 선행; Lean `r03_empty_road_cycle_precedes_dup`).
   2) 정점 범위 초과 / 중복 정점 / 빈 셀(`mass[u] == 0`) / 허용 회전 부재 `(u, v)` → `CYCLE_EDGE_INVALID`(`D06_N07`).
   3) 선두 목적지 메타데이터가 제공되어야 하며(비공백 `cycles` 시 누락 불허) `dest(head(u)) != v` → `CYCLE_HEAD_MISMATCH`(`D06_N08`).
