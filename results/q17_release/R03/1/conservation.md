# R03 시각별 셀·차종·순환·완료 보존 법칙

1. **전 시각 셀 보존(Lean `r03_per_cell_conservation_sum`)**: 모든 관측 시각 `t_m` 및 모든 셀 `i`에 대해 정수 `E_i(t_m) ≥ X_i(t_m)`, `E_i(t_m) - X_i(t_m) = M_i(t_m)`, `E_i(t_m) ≥ E_i(t_{m-1})`, `X_i(t_m) ≥ X_i(t_{m-1})`가 성립해야 한다.
2. **전 시각 차종 원장 및 합계(`INTERMEDIATE_LEDGER`, `TOTALS_DIMENSION`, `TOTALS_VALUE`)**:
   - 모든 관측 시각 `t_m`에서 `ledger[t_m].len() == 3`, `totals[t_m].len() >= 2` (정확히 `offered, exited`의 검증 가능 길이; Q17 계약에서는 `totals` 길이 2 이하 단축을 `TOTALS_DIMENSION`으로 거부).
   - `totals[t_m][0] == Σ_k ledger[t_m][k][0]`, `totals[t_m][1] == Σ_k ledger[t_m][k][1]`, `offered_k(t_m) ≥ exited_k(t_m)`, 전 시각 단조 비감소, 그리고 `t_m` 시점의 `Σ_k (offered_k - exited_k) == Σ_i (M_i(t_m) + P_i(t_m))`.
3. **완료 수 잔차 은폐 반례(Lean `r03_post_exit_residual_masks_decrement`)**:
   - `post_exit := exited - completed`로 정의하면 `completed`를 1 줄여도 `completed + post_exit == exited`가 유지되어 단독 원장 잔차는 `0`이다(`D06_N06`). 따라서 `trip_table.csv` 또는 여정 완료 원시 기록과 반드시 교차검증해야 한다(`COMPLETION_MISMATCH`).
4. **교착 순환 검증 순서**:
   - `gridlock > 0`이면서 도로 전체 재고 `Σ_i M_i == 0`이면 정점 중복 검사보다 먼저 `CYCLE_ON_EMPTY_ROAD`로 거부한다(`D06_N01`).
   - 각 순환 정점 `u`는 `M_u > 0`이어야 하며 연속 간선 `(u, v)`(끝→처음 포함)는 중복 정점 없는 유효 방향 간선이어야 한다(`CYCLE_EDGE_INVALID`, `D06_N07`).
   - 선두 목적지 정보가 제공된 경우 `dest(head(u)) == v`여야 한다(`CYCLE_HEAD_MISMATCH`, `D06_N08`).

- 복잡도: `O(|digests| · (|cells| + 3))`. 구현: `C03`.
- 문헌: Daganzo (1995) CTM Part II 거시 보존과의 차이(이산 차체·예약·반환 지연 분리) 명시.
