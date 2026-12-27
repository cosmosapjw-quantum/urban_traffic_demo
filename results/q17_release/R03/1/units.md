# R03 차원표 및 복제 배율(`replica_scale`) 단위 규약

| 물리량 | 코드 필드 | 단위 | 복제 `r ∈ [1,64]` 관계 |
|---|---|---|---|
| 차량 ID | `vtrips[id]` | `1` (정수) | `car` 요청 수만 `r`배 스케일, `bus` 노선 운행은 고정(`B02` 실측 `r=1:4+2, r=2:7+2, r=64:228+2`) |
| 계산 원자 | `cells.mass[i]`, `cells.pending[i]` | `atom` (`queue.len()`) | `whole-footprint` 모드에서 `1 atom = 1 vehicle` (`on_road = Σ queue.len()`, `pending = Σ pending.len()`) |
| 승객 수 | `persons.requested/completed` | `person` | 차량 수와 별도 장부로 분리 |
| 차종 순서 | `vehicles.modes` | `["car","freight","bus"]` | 배열 인덱스 `0, 1, 2` 고정 |
| 저장 길이·점유·파동 | `S, O, R, H, A, B` | `m` | `f64` SI 미터 |
| 시각 | `time_s`, `t_s` | `s` | 단조 증가 (`t_{i+1} > t_i`) |

- 이중 배율 배제: `cells.mass` 합이 곧 `vehicles.on_road`(원자 수)와 정확히 같아야 하며 `on_road * r` 곱셈은 금지된다.
- 범위·결속: `1 ≤ r ≤ 64`(`REPLICA_RANGE`)이며 `day["replica_scale"] == day["integerization"]["replica_scale"] == parse_replica(run_spec)`(`REPLICA_BINDING`).
