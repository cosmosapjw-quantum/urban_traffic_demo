# R03/3 차원표 및 엔진 전체 복제 배율(`replica_scale`) 규약

## R10 반증 검토 반영 (B1, B5)
| 물리량 | 코드 필드 | 단위 | 엔진 전체 복제 `r ∈ [1, 64]` 관계 |
|---|---|---|---|
| 차량 ID | `vtrips[id]` | `1` (정수) | `car` 요청량은 `systematic(amounts * m)`(`v1_qim_engine.rs:1376`), `freight` 투어는 `r`회 복제(`p.1 /= m`, `:1293-1307`), 내부 인원 `int_out`은 `systematic(amounts[0] * m)`(`:1440`), 도로 저장/용량은 `replica` 배(`v1_qim_road.rs:8,754`). `engine.realization.is_some()`이면 `replica == 1 && mm.is_some()` 필수(`:987`). `diamond9`에서 `bus=2` 고정(`r=1:4+2, r=2:7+2, r=64:228+2`)은 `freight`/내부 여정이 없는 `diamond9` 특수 사례에만 해당한다. |
| 계산 원자 | `cells.mass[i]`, `cells.pending[i]` | `atom` | `whole-footprint` 모드에서 `a.mass == 1.0`인 경우에만 `1 atom == 1 vehicle`. `bulk` 부동소수 모드는 별도 오차 규약을 따른다. |
| 도로 위 / 대기 | 직렬화 `vehicles.on_road`, `vehicles.pending_entry` | `atom` | **주의**: 직렬화 JSON `vehicles.on_road = Σ queue.len()` (`v1_qim_engine.rs:2718`), `vehicles.pending_entry = Σ pending.len()` (`:2719`). 내부 `check()`(`:2252`)는 합산 `queue.len() + pending.len()`을 지역 변수 `on_road`라 부르므로 혼동 금지. |
| 승객 수 | `persons.requested/completed` | `person` | 차량 수와 별도 장부로 분리 |
| 차종 순서 | `vehicles.modes` | `["car","freight","bus"]` | 배열 인덱스 `0, 1, 2` 고정 |
| 저장·점유·파동 | `S, O, R, H, A, B` | `m` | `f64` SI 미터 |
| 시각 | `time_s`, `t_s` | `s` | 단조 증가 (`t_{i+1} > t_i`) |

- 이중 배율 배제: `cells.mass` 합은 `vehicles.on_road`와 정확히 일치해야 하며 `on_road * r` 곱셈은 금지된다.
- 범위·결속: `1 ≤ r ≤ 64`(`REPLICA_RANGE`), `day["replica_scale"] == day["integerization"]["replica_scale"] == parse_replica(run_spec)`(`REPLICA_BINDING`, 단 `integerization`이 객체일 때 필수 대조).
