# R03 1 PASS

- 모드 순서 `["car","freight","bus"]`, 원시 셀 재고 보존 $E^{\text{in}}-E^{\text{out}}=M$, 단조성, `replica_scale` 단위 환산, 필수 `stuck_census` 스키마를 확정했다.
- 합계 상쇄 반례(`[0,2]` vs `[1,1]`)와 교착 미상(`{}`)의 위험을 Lean 4(`r03_aggregate_misses_cancelling_error`, `0 sorry`)와 함께 증명했다.

Q16-PARENTS B02@1@9c0f4699b7be2bdf5d965df2eb8a00644a563349e47e30de774f5923c542eaa5
Q16-AUDIT eab8745931c3080293bb7bf920043fae8725ce8d3b4948f837eef83945e1d55a
