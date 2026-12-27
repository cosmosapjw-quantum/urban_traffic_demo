# R03 시각별 차량·셀·승객 보존식

- **정의와 단위**:
  - 차량 수 (`veh`, 정수 `u128`): 모드 순서 고정 `M = ["car", "freight", "bus"]`.
  - 도로 원자 수 (`atom`, 정수 `u64 <= 2^53-1`): `replica_scale = r`일 때 차량 수 $= \text{atom} / r$ (`r = 1` 기본).
  - 승객 수 (`pax`, 정수 `u64`): 별도 장부(`persons`, `multimodal`). 차량 통행 수와 혼산 금지.
- **정리 R03.1 (모드별 차량 사건 증분 보존)**: 각 모드 $m \in M$과 시각 $t$에서:
  $$\text{offered}_m(t) = \text{pending}_m(t) + \text{on\_road}_m(t) + (\text{exited}_m(t) - \text{completed}_m(t)) + \text{completed}_m(t)$$
  출발(`offered+1, pending+1`), 진입(`pending-1, on_road+1`), 이탈(`on_road-1, exited+1`), 완료(`completed+1`) 전부가 불변식을 보존하며, 모드 합산 시 내부 이동이 상쇄된다.
- **정리 R03.2 (원시 셀 재고 보존 및 단조성)**: 초기 $M_c(0)=0, E_c^{\text{in}}(0)=E_c^{\text{out}}(0)=0$에서 모든 원시 셀 $c$와 관측 시각 $t_1 < t_2$에 대해:
  $$E_c^{\text{in}}(t) - E_c^{\text{out}}(t) = M_c(t) \ge 0,\quad E_c^{\text{in}}(t_1) \le E_c^{\text{in}}(t_2),\quad E_c^{\text{out}}(t_1) \le E_c^{\text{out}}(t_2)$$
  종단 시각에서 $\sum_c M_c(T) = \text{on\_road}(T) \cdot r$ 및 $\sum_c P_c(T) = \text{pending}(T) \cdot r$. (Lean 4: `r03_two_cell_conservation`, `r03_monotone_entered_step`)
- **최소 반례 (합계 상쇄 및 교착 미상)**:
  1. `entered=[0, 2], exited=[0, 0], mass=[1, 1]`: 합계 `2 == 2`이나 셀 0에서 `0 != 1`, 셀 1에서 `2 != 1` (Lean 4: `r03_aggregate_misses_cancelling_error`).
  2. `vehicles.modes = ["car","car","car"]`: 배열 길이와 합계만으로 모드 치환 검출 불가.
  3. `stuck_census = {}`: 미상 상태를 `0`으로 치환하면 교착 은폐 가능.
- **필수 `stuck_census` 스키마**: `t`, `admission`, `law`, `heads_waiting_physical`, `heads_waiting_reservation`, `heads_claimed_in_service`, `heads_partly_served_unclaimed`, `physical_gridlock_cycles`, `cells_in_physical_cycles`, `cycles`, `held_total_m` 전 항목 필수(자료형·비음수 검증).
- **복잡도**: 관측 $K$개·원시 셀 $N$개에서 $O(K N)$ 시간, $O(N)$ 보조공간.
- **구현 대응·유효 범위**: `crates/metroflow-control/src/qim_exec_replay.rs` (`validate_day_receipt`).
