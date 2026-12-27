# R02 미확정 비용의 직렬화와 재시작 보존

- **정의 (단위: 시간 s, IEEE-754 `binary64` 비트 `u64`)**: 비용 경계 상태 공간을 서로소 합타입 $\mathcal{C}$로 분리한다:
  - `Finite { bits: u64 }` (`f64::from_bits(bits).is_finite() && >= 0.0`, `-0.0`은 `+0.0` 정규화)
  - `UnboundedUpper` (아직 유한 상한 미확정, 구판 `+inf`에 대응)
  - `Unreachable` (도달 불가)
  - `ArithFailure` (산술 오버플로·비유한 실패)
- **와이어 스키마 `metroflow.trip_restart.v3`**:
  - `schema`: `"metroflow.trip_restart.v3"`
  - `interrupted`: `(trip_id, domain, status, lower: WireBound, upper: WireBound, env_lower: WireBound, frontier_min: WireBound, incumbent_path, replay_cost: Option<WireBound>, expansions, used_fifo_fast_path)`
  - 불변 질의 튜플 `Q` = `(v3_tag, input_digest, graph_digest, trip_id, start, target, offer_bits, domain, previous_budget, status)` → `query_seal`.
- **허용 조합 불변식**: `TripRestart`는 `status.is_unresolved()`만 허용하며, `incumbent_path.is_empty()`이면 `upper == UnboundedUpper && replay_cost.is_none()`이어야 하고, `!incumbent_path.is_empty()`이면 `upper == Finite && replay_cost == Some(upper)`이어야 한다.
- **정리 R02.1 (왕복 항등성·모호 `null` 배제)**: 태그 기반 `WireBound`에 대해 `decode(encode(w)) = w`가 모든 `u64` 유한 비음수 비트 및 특이 태그에서 성립하며 JSON `null`을 절대 방출하지 않는다. (Lean 4: `r02_wire_tag_separates_unbounded_from_finite`, `r02_roundtrip_id`)
- **정리 R02.2 (구판 호환·신선 재탐색)**: 유한 비용 `v2` 토큰만 하위 호환 읽기를 허용하고, `upper_s: null`·`replay_cost_s: null` 등 모호한 `v2` 토큰·`NaN`·`-inf`·모순 상태·잘린 JSON은 즉시 거부한다. 재시작 시 과거 상·하한·경로는 계산 전제로 재사용하지 않으며, 검증된 `Q`로 새 아레나에서 `solve_batch`를 수행해 메모리 재개와 디스크 재개가 비트 동일하다.
- **최소 반례**: `unbounded_restart` (`budget=0`, `upper_s=+inf`, `replay_cost_s=None` → `v2`에서 `null`로 실패, `v3`에서 `UnboundedUpper`로 정확 왕복 후 예산 `50,000`에서 `Exact 1e308 s`).
- **복잡도**: 직렬화/검증 $O(|\text{path}| + |\text{digests}|)$, 재탐색은 예산 내 독립 수행.
- **구현 대응·유효 범위**: `crates/metroflow-control/src/q10_tdsp.rs` (`TripRestart`, `WireBound`). 차량 체크포인트(`QIMSTAT4/5`)와 분리.
