# R02 폐쇄 함수와 순차 반올림

## 1. 정규화된 반열린 폐쇄 합집합과 개방 시각 $O_c(t)$

각 셀 $c$의 유효 폐쇄 구간은 `f <= 0.0`, 유한, `0 <= a < b`를 만족하는 반열린 구간 `[a, b)`다. 닿거나 겹치는 구간(`a_{k+1} <= b_k`)을 병합해 서로소 정렬 리스트 $U_c = \bigsqcup_m [a_m, b_m)$ (`a_0 < b_0 < a_1 < b_1 < ...`)를 얻는다.

유한 비음수 시각 $t \ge 0$에 대한 개방 시각 함수는 다음과 같이 정의된다:
$$O_c(t) = \begin{cases} b_m & \text{if } \exists m,\; a_m \le t < b_m, \\ t & \text{otherwise.} \end{cases}$$

- **단조성**: $t_1 \le t_2 \implies O_c(t_1) \le O_c(t_2)$.
- **멱등성**: $O_c(O_c(t)) = O_c(t)$ (병합된 구간이 서로소이므로 $b_m \notin U_c$).
- **지연성**: $t \le O_c(t)$.
- **무효 입력 거부**: `t`, `a`, `b`, `f` 중 `NaN`, `±inf`, 또는 `t < 0`이 존재하면 계산을 거부(`Err` 또는 `f64::NAN`)한다. 임의 epsilon·시간 반올림·`fast-math`는 금지한다.

## 2. 단일 셀 IEEE-754 binary64 통과 연산 순서

`ExPostGraph::through(c, t)`와 `CertifiedTdspGraph::through(c, t)` 모두 정확히 다음 순서로 계산한다:
1. $u = O_c(t)$ (끝점 $b_m$을 직접 반환; 절대 `t + (b_m - t)`를 계산하지 않음).
2. $k = \text{clamp}(\lfloor u / 60.0 \rfloor,\; 0,\; 1439)$ (1,440개 60초 구간, `u >= 86400.0`은 마지막 구간 `1439` 고정).
3. $d = \text{delay}_{c, k}$ (유한 비음수 초).
4. $v = \text{fl}(\text{fl}(u + \text{car\_free}_c) + d)$ (반드시 `(u + free) + d` 괄호 순서 유지).
5. $\text{arr} = O_c(v)$; `!arr.is_finite()`이면 오버플로로 거부.

## 3. $t_0 = 1 - 2^{-48}$, $b = \text{next\_down}(59.0)$ 비트 분기 유도

`B01`의 `consistent_closure_boundary_across_public_replays` 사례(`free_0 = 1.0`, `free_1 = 1.0`, 셀 0 폐쇄 `[0, b)`, `bin_delays[0][1] = 100.0`, `bin_delays[1] = 0`):

- $t_0 = 1.0 - 2^{-48} \approx 0.99999999999999645$ (지수 $2^{-1}$, $\text{ulp} = 2^{-53}$).
- $b = \text{next\_down}(59.0) = 59.0 - 2^{-47} \approx 58.99999999999999289$ (지수 $2^5$, $\text{ulp} = 2^{-47}$).
- **구 `ExPostGraph::through` (오류)**:
  1. `closure_wait_exact`가 `b - t_0`를 계산: 정확한 차이는 $58.0 - 2^{-47} + 2^{-48} = 58.0 - 2^{-48}$이며, 구간 $[32, 64)$의 반간격은 $2^{-48}$이므로 tie-to-even 반올림 결과 `fl(b - t_0) = 58.0`.
  2. `fl(t_0 + 58.0)`의 정확한 값은 $59.0 - 2^{-48}$이며, 역시 tie-to-even으로 `59.0`으로 반올림된다!
  3. 따라서 셀 1 진입 시각이 `59.0 + 1.0 = 60.0` (bin **1**, 지연 `0.0 s`)가 되어 총 비용 `60.0 s`를 반환한다.
- **정본 직접 끝점 대입 (`open_exact` 통일)**:
  1. `u = b = next_down(59.0)`를 반올림 없이 그대로 반환.
  2. `fl(b + 1.0) = next_down(60.0)` (bin **0**, 지연 `100.0 s`).
  3. 셀 1 완료 시각 = `next_down(60.0) + 1.0 + 100.0 = 161.0 - 2^{-47}` $\implies$ 비용 `((b + 1.0) + 1.0 + 100.0) - t_0 = 160.0 s`!
- 따라서 두 API는 정확히 `100.0 s` 갈렸으며, 정본은 `160.0 s`다.

## 4. 단조성 구별

$O_c$는 단조 비감소 함수이지만, 지연 감소가 있는 경우($\text{delay}_{c, k} > \text{delay}_{c, k+1}$) 셀 통과 함수 $\text{through}_c(t)$는 **비단조(non-FIFO)**일 수 있다(`54 s` 반례 최적 비용 `76.49999999985448 s` 유지). 따라서 `through`의 비단조성은 오류로 취급하지 않고 `CertifiedTdspGraph::all_fifo == false` 경로로 정확히 처리한다.
