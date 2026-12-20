# R03 경로 인증과 미결 경계

## 1. 인증 구간 $[L, U]$ 건전성 명제

`CertifiedTdspGraph`에서 출발 셀 $s$, 도착 셀 $t$, 제안 시각 $t_0 \ge 0$, 허용 경로 도메인 $\mathcal{D} \in \{\text{SimpleCell}, \text{Walk}\}$에 대한 실제 최단 소요시간을 $m^* = \inf_{P \in \mathcal{P}_{\mathcal{D}}(s, t)} \text{cost}(P, t_0)$ (경로 부재 시 $+\infty$)라 하자.

**정리 (구간 건전성과 정확 판정)**:
1. **FIFO 고속 경로 (`all_fifo == true`만 허용)**: 모든 셀의 통과 함수 $\text{through}_c$가 단조 비감소일 때만 선행 도착 지배($a_1(v) \le a_2(v) \implies \text{cost}(P_1) \le \text{cost}(P_2)$)가 성립하므로, 단일 레이블 Dijkstra가 정확한 최솟값 $m^*$을 찾고 `Exact` ($L = U = m^*$)를 반환한다.
2. **비FIFO 탐색 (`all_fifo == false`)**:
   - **상한 $U$**: 모든 incumbent 경로 $P$는 반드시 `replay_path(P, s, t, t_0, D)`로 실제 합법성 및 `R02` 비용을 검증한다. 따라서 항상 $m^* \le U$.
   - **하한 $L$**: 각 셀의 단조 하한 포락선 `env_rows`($e_c(u) \le \inf_{u' \ge u} \text{through}_c(u')$), 역방향 자유흐름 하한 `reverse_h_free`, 역방향 최대 도착 시각 `latest_exits`는 허용 경로를 배제하지 않는 안전한 완화이므로 항상 $L \le m^*$.
   - **예산 소진**: `max_expansions`, `max_frontier`, `max_time_ms` 소진 시 잔여 frontier 최솟값과 incumbent 사이의 `[L, U]` (`L < U`)를 `Unresolved`로 반환한다. 제한 소진을 `Exact`로 승격하지 않는다.
   - **정확 판정**: `Exact`는 오직 $L = U$ (또는 미탐색 frontier가 모두 $U$ 이상으로 가지치기됨)일 때만 부여하며, 이때 $L = U = m^*$.

## 2. `TripRestart`와 `solve_trip_with_hfree`의 계약 구분

- **`TripRestart`**: 이전 미결 질의의 외부 `input_digest`뿐만 아니라 **`graph_digest`** (`R01`)를 함께 결속한다. `restart()`는 두 digest, 인덱스 범위, 도메인 일치 및 `lower_s <= upper_s` 역전 부재를 검증한 뒤 새 예산으로 재탐색한다.
- **`solve_trip_with_hfree`**: 호출자가 전달한 `ReverseHFree`를 무시하고 재계산하던 구 동작을 제거하고, `h.graph_digest == self.graph_digest && h.target == q.target` 불일치 시 즉시 `Err`를 반환한다.

## 3. 반증 시험표 (`C02`–`C04` 연결)

| 시험 사례 | 기대 결과 | 위반 판정 조건 |
|---|---|---|
| 소형 비FIFO 그래프 전수 열거 | `L <= m* <= U`, `Exact => U == m*` | 최적 경로 배제 또는 구간 역전 |
| 도달 불가 (`s -> t` 경로 없음) | `Unreachable`, `[+inf, +inf]` | `0` 또는 유한값 강제 반환 |
| 시작 == 도착 (`s == t`) | `Exact`, `[through(s, t0) - t0, ...]` | 빈 경로 또는 폐쇄 누락 |
| `Walk` vs `SimpleCell` | `cost(Walk) <= cost(SimpleCell)` | 단순경로에 중복 셀 허용 |
| `rebuild_from_expost` 후 구 `ReverseHFree`/`TripRestart` | 즉시 `Err` | 교차 세대 재사용 허용 |
| 예산 소진 후 재시작 | `Unresolved` 유지 또는 `Exact` 수렴 | 미결을 `Exact`로 승격 |
| 폐쇄 경계(`b = next_down(59)`) | `ExPost == Certified == Oracle == 160.0` | API 간 1비트 이상 불일치 |
| `54 s` 비FIFO 반례 | `Exact`, `76.49999999985448` 유지 | 최적 우회 경로 누락 |
