# R03 최적 경로 인증 구간과 독립 기준값

## 1. 정의와 표기

유한 유향 그래프 $G=(V, A)$, 도착함수 `through(c, t)` (R01에서 `[0, +∞]`로 확장), 질의 $q=(\text{start}, \text{target}, t_0)$ (`t_0` 유한 비음수), 도메인 $D \in \{\text{SimpleCell}, \text{Walk}\}$에 대해:
- 합법 경로 $P=(c_0,\dots,c_k)$의 재생 비용은 $c(P) = t_k - t_0$ (단 $t_0' = \text{through}(c_0, t_0)$, $t_i = \text{through}(c_i, t_{i-1})$). 모든 중간 시각이 유한이면 $c(P) \in [0, +\infty)$.
- 유한 최적 비용 $b^*(q, D) = \inf \{ c(P) \mid P \text{ legal in } D, \text{ all steps finite} \}$.
- 도메인별 도달 가능 집합이 비어 있지 않으나 모든 합법 경로가 유한 `f64` 범위를 초과하면 **범위 오류(`Err`)**로 반환하고 `Unreachable`이나 `Exact`와 혼동하지 않는다.

## 2. 정리 R03.1 (`L <= b* <= U` 구간 건전성)

`solve_trip_inner`의 매 확장 시점에:
1. 상한 `best_u`는 반드시 `replay_path(&best_path, start, target, t0, D) == Ok(u)`로 검증된 유한 비용이거나 아직 유한 경로가 없을 때 $+\infty$다. 따라서 유한 `best_u`는 항상 $b^* \le \text{best\_u}$를 만족한다.
2. **하한 `env_lb`**: 완화 도착함수 `through_env(c, t)`는 R01 정리 R01.2에 의해 단조 비감소이며 `through_env(c, t) <= through(c, t)` (모든 $t \in [0, +\infty]$). `through_env(c, t) >= t`이므로 `potential`을 쓰는 역방향/순방향 완화 다익스트라는 모든 합법 경로의 실제 도착시각보다 크지 않은 값을 반환한다. 따라서 `env_lb <= b*`.
3. **비유한 `env_path` 방어 (신규 불변식)**: `forward_single_label(..., use_envelope=true)`가 반환한 `env_path`가 실제 `replay_path`에서 비유한 오버플로(`Err`)를 일으킬 수 있다(`B01` 사례: `[0,1,4]` 비용 `2e308 > f64::MAX`). 기존 코드는 여기서 `self.replay_path(&best_path, ...)?`로 즉시 실패해 유한 우회 경로 `[0,2,1,4]`(`1e308`)를 놓쳤다. **수정 계약**:
   - 초기 `best_u = f64::INFINITY`, `best_path = Vec::new()`.
   - `env_path` 및 단일 라벨 `sl_path`, 1-hop splice, 2-leg waypoint 후보는 `replay_path`가 유한 `Ok(c)`를 반환하고 `c < best_u`일 때만 `best_u`/`best_path`를 갱신한다.
   - `env_lb`가 유한이면 하한으로 유지하되, `+∞`이면 `through(start, t0) - t0`(또는 범위 오류 판정)로 내린다.
4. **프런티어 하한 `frontier_f`**: `admissible_f(u, t)`는 `t - t0` 및 (적용 시) `through_env(target, next_down(t + p[u])) - t0`의 최댓값이며, `entry_potential`이 1 tick(`2^-28 s`) 내림과 `2^20 s` 상한으로 과대추정 불가능함이 보장된다. 최소 힙의 최소값 `f_val`과 미삽입 자식 `fv`, 잔여 힙 최솟값 `top_f`에 대해 `safe_f = min(f_val, fv, top_f)`는 아직 탐색되지 않은 모든 경로 비용의 하한이다.
5. **반환 시 하한**: `safe_l = next_down_pos(env_lb.max(safe_f.min(best_u)).min(best_u))`는 $L \le b^* \le U$를 만족한다.

*증명 스케치*: 임의의 유한 최적 경로 $P^*$가 종료 시점에 발견되지 않았다면, 그 최초 미확장 접두 $(u, t)$는 (a) 이미 `f_val >= best_u`로 가지치기되었거나(이 경우 $c(P^*) \ge \text{best\_u}$, 모순), (b) `reverse` 역방향 최단 도달 한계 `t > scratch.latest[u]`로 탈락했거나(유한 `best_u`보다 나쁜 경로), (c) 프런티어/미삽입 자식 집합에 남아 있으므로 $c(P^*) \ge \text{safe\_f}$. `env_lb <= c(P*)`를 결합하면 `safe_l <= b* <= best_u`. □

## 3. 상태별 반환 계약 (Exact / Unresolved / Unreachable / Overflow Err)

|상태|필수 조건|금지 사항|
|---|---|---|
|`Ok(Exact)`|유한 `best_path`가 `replay_path == Ok(u)`이고 프런티어가 공집합 또는 `top_f >= best_u`, 비유한 미탐색 분기 없음|`best_u == +inf` 또는 `env_lb`가 유한인데 오버플로 경로 존재 가능성 미해소 시 금지|
|`Ok(Unresolved*)`|예산(확장/프런티어/시간) 소진, `lower_s <= upper_s`, `lower_s` 유한 비음수|`Unresolved`를 `Exact`로 승격 금지; 유한 `incumbent` 미발견 시 `upper_s = +inf`, `incumbent_path = []`|
|`Ok(Unreachable)`|정적 역방향 도달 가능성 `h_free[start] == +inf`|`0`으로 강제 치환 금지|
|`Err(Overflow/Range)`|정적 도달 가능하나 유한 `f64` 비용 경로가 전무(또는 `all_fifo`에서 유한 경로 부재 및 오버플로 확인)|`Unreachable`이나 `Exact` 위장 금지; 최초 비유한 연산과 셀/시각 사유 포함|

## 4. `Walk` 종료성과 반례 검증 기준

- **종료 정리 R03.2 (`Walk`)**: 모든 셀 $c$에서 $\text{car\_free}[c] \ge \delta = \text{min\_free\_s} > 0$이고 유한 상한 $U < +\infty$가 확보되면, 임의의 합법 Walk의 셀 수 $|P|$는 $|P| \le \lfloor U / \delta \rfloor + 1$로 유계다(`q10_theory.rs`: $U = 1000\text{ s}$ 예). 다만 `t0`가 커서 `t + delta == t` (부동소수점 덧셈 흡수, R01 §5)가 발생하면 `walk_seen` 상태 `(cell, t_exit.to_bits())`만으로 순환이 무한히 반복될 수는 없으나 유한 이산 도달 상태 수가 커질 수 있다. 따라서 `Walk` 길이 제한으로 잘린 결과에는 절대 `Exact`를 부여하지 않으며, 독립 열거 오라클(`C04`)은 `min_free_s > 0` 및 `U` 유계 그래프만 사용한다.
- **SimpleCell 지배 금지 반례**: 비FIFO 및 `SimpleCell` 도메인에서 경로 이력이 다른 두 라벨 `(u, t1)`과 `(u, t2)`(`t1 < t2`)는 (a) 비FIFO 하락 때문에 `t2`가 더 빠른 도착을 줄 수 있고, (b) `t1`이 이미 미래 병목 셀을 방문했을 수 있으므로 단순 지배 제거는 최적성을 깬다.
- **고정 회귀 기준값**:
  - `B01` 유한 오버플로 사례: `[1, 1e308, 59, 1.5e308, 1]`, 셀 1 bin 0 지연 `1e308` -> `Ok(Exact 1e308)` via `[0, 2, 1, 4]` (단, `t0 = 0`, `t_exit` 유한 검산 통과 필수).
  - Q13 `54 s` 반례(`q13_bounds.rs`): 체인 길이 `n in {1,2,31,32,100,256}`, `t0 = 39600 - 0.1*(n-start)`, 셀 `n` bin `660` 지연 `54 s` -> 정확한 `entry + 1 + (54 if entry >= 39600 else 0) - t0` 및 `limited.lower_s >= 1.0`. (`C04`에서 `76.49999999985448 s` Q13 증인도 그대로 재검증.)
  - 소형 DAG 및 유계 Walk 독립 전수 열거(`C04` `tests/q15_independent_oracle.rs`): 제품 완화·재생·점수 함수를 재사용하지 않는다.

## 5. 적용 한계와 구현 대응

- `solve_trip_inner`의 `h_free`·`entry_potential`이 `f64::MAX`에 포화되거나 `t >= 2^20 s`이면 `admissible_f`는 `t - t0`로 보수적으로 강등된다(`Exact` 건전성 유지, 성능만 저하).
- 구현 대응: `C02` (`q10_tdsp.rs::solve_trip_inner`, `forward_single_label`, `tighten_incumbent_via_waypoints`), `C04` (`tests/q15_independent_oracle.rs`).
