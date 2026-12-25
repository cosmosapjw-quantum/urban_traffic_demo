# R01 유한 입력의 연산 범위와 FIFO 판정

## 1. 정의와 단위

- 모든 시각 $t$, 자유주행시간 $f_c$, 구간 지연 $d_{c,b}$, 창 경계 $[a,b)$는 SI 초(s), IEEE-754 binary64 ($\mathbb{F}_{64}$, 양의 유한 최대값 $M = \text{f64::MAX} \approx 1.7976931348623157 \times 10^{308}$).
- 확장 비음수 시각 집합: $\overline{\mathbb{F}}_{64}^+ = \{x \in \mathbb{F}_{64} : x \ge 0\} \cup \{+\infty\}$.
- 구간 폭 $W = 60.0\text{ s}$, 구간 수 $B = 1440$ ($b \in \{0,\dots,1439\}$).
- 그래프 입력 계약: $n = \text{n\_cells} > 0$, 모든 셀 $c$에서 $f_c \in \mathbb{F}_{64}, f_c > 0$, 모든 지연 $d_{c,b} \in \mathbb{F}_{64}, d_{c,b} \ge 0$, 모든 폐쇄 창 $[a,b)$에서 $a,b \in \mathbb{F}_{64}, a < b$, 병합 후 서로소 정렬 창 집합 $\mathcal{I}_c$.

## 2. 연산식별 정의역·반올림·최초 비유한 지점

|연산|식 (binary64 반올림 RN-even)|유효 정의역|비유한 발생 조건 및 기존 결함|
|---|---|---|---|
|`bin_index_clamped(t)`|$\text{clamp}(\lfloor t / 60 \rfloor, 0, 1439)$|$t \in \overline{\mathbb{F}}_{64}^+$|`t = NaN`일 때 Rust `as isize` 포화로 `0` 묵시 변환; `t = +inf`일 때 `1439`|
|`open_exact(c, t)`|$\text{if } \exists [a,b)\in\mathcal{I}_c, a\le t<b \text{ then } b \text{ else } t$|$t \in \overline{\mathbb{F}}_{64}^+$|**결함**: `!t.is_finite()`를 모두 `NaN`으로 바꿔 `t = +inf`를 `NaN`으로 오염|
|`through_from_tin(c, t_in)`|$\text{open\_exact}(c, \text{rn}(t_{\text{in}} + f_c) +_{\text{rn}} d_{c,b(t_{\text{in}})})$|$t_{\text{in}} \in \overline{\mathbb{F}}_{64}^+$|유한 $t_{\text{in}}, f_c, d_{c,b}$에서도 덧셈 오버플로로 $a = +\infty$ 발생 가능|
|`through(c, t)`|$\text{through\_from\_tin}(c, \text{open\_exact}(c, t))$|$t \in \overline{\mathbb{F}}_{64}^+$|`t_in + f_c + d = +inf` → 기존 `open_exact(+inf) = NaN`|
|FIFO 판정(`from_expost`)|$d_{c,b-1} > d_{c,b}$인 각 $b\in[1,1439]$에서 $L_b = \text{through\_from\_tin}(c, (60b).\text{next\_down}())$, $R_b = \text{through\_from\_tin}(c, 60b)$|$b \in \{1,\dots,1439\}$|**결함**: $L_b = \text{NaN}$이면 `NaN > R_b`가 `false`가 되어 비FIFO 셀을 FIFO로 오판|
|`through_env(c, t)`|$\min(\text{through\_from\_tin}(c, t_{\text{in}}), \text{suf}_c[b(t_{\text{in}})+1])$|$t \in \overline{\mathbb{F}}_{64}^+$|$\text{NaN}$ 비교 시 Rust `f64::min`이 비NaN쪽을 택해 하한 보전 파괴 가능|
|`reverse_h_free`|$\text{step} = \min(\text{rn}(f_v + h[v]), M)$|$v \in [0,n)$|`+inf`는 위상적 도달 불가 전용 예약값; `q10_theory::reverse_h_free`에는 `.min(M)` 누락|
|`forward_single_label`|단일 라벨 Dijkstra 완화|$a_v < \text{dist}[v]$|`NaN` 반환 시 `seen[v]==sid && NaN < dist[v]`가 거짓으로 탈락|
|`replay_path`|순차 `t = through(c, t)`, `require(t.is_finite())`|유효 경로|`Err("non-finite route time")` 반환 시 호출자(`solve_trip_inner`)가 전체 쿼리를 중단|
|`admissible_f`|$\max(\text{rn}(t-t_0), \text{through\_env}(\text{target}, \text{entry}) - t_0)$|$t \in \mathbb{F}_{64}^+$|$t$ 또는 $\text{entry}$ 오버플로 금지|

## 3. 정리와 증명

### 정리 R01.1 (확장 반직선 위 `open_exact`의 약단조성 및 NaN 차단)
`open_exact(c, t)`를 `if t.is_nan() || t < 0.0 { NaN } else if t == +inf { +inf } else { ... }`로 정의하면 $\overline{\mathbb{F}}_{64}^+$ 위에서:
1. 유한·무한 모든 비음수 입력에 대해 결과는 $\overline{\mathbb{F}}_{64}^+$에 속한다(`NaN` 미발생).
2. $t_1 \le t_2 \implies \text{open\_exact}(c, t_1) \le \text{open\_exact}(c, t_2)$.
3. $t \le \text{open\_exact}(c, t)$ (팽창성) 및 $\text{open\_exact}(c, \text{open\_exact}(c, t)) = \text{open\_exact}(c, t)$ (멱등성).

**증명.** $\mathcal{I}_c = \{[a_k, b_k)\}_{k=1}^m$는 정렬·서로소·유한($b_k \le M < +\infty$)이다. $t = +\infty$이면 어느 구간에도 속하지 않으므로 $+\infty$ 반환. 유한 $t_1 \le t_2$에서: (a) 둘 다 구간 밖이면 $t_1 \le t_2$; (b) $t_1 \in [a_i,b_i)$, $t_2$ 구간 밖이면 서로소이므로 $b_i \le t_2$; (c) $t_1$ 구간 밖, $t_2 \in [a_j,b_j)$이면 $t_1 \le t_2 < b_j$; (d) $t_1 \in [a_i,b_i), t_2 \in [a_j,b_j)$이면 $i \le j$이므로 $b_i \le b_j$. 팽창성은 $t < b_k$에서 즉시 성립, 멱등성은 서로소성으로 $b_k \notin \bigcup \mathcal{I}_c$이므로 성립. $\square$

### 정리 R01.2 (IEEE-754 RN-even 기반 FIFO 판정의 필요충분 조건)
정리 R01.1 하에서 셀 $c$가 $\overline{\mathbb{F}}_{64}^+$ 위에서 단조비감소(`through(c, t1) <= through(c, t2)`)할 충분조건(및 지연 구간 경계에 대한 필요충분조건)은 모든 $b \in \{1,\dots,1439\}$에 대해 $d_{c,b-1} \le d_{c,b}$이거나 $(L_b \in \mathbb{F}_{64} \land R_b \in \mathbb{F}_{64} \land L_b \le R_b)$인 것이다.

**증명.** IEEE-754 RN-even 덧셈은 두 피연산자에 대해 약단조다. 고정된 bin $b$ 내부에서 $d_{c,b}$는 상수이므로 $t_1 \le t_2 \implies \text{rn}(\text{rn}(t_1 + f_c) + d_{c,b}) \le \text{rn}(\text{rn}(t_2 + f_c) + d_{c,b})$, 여기에 정리 R01.1을 합성하면 각 bin 내부에서 `through_from_tin(c, ·)`는 약단조다(오버플로해 $+\infty$가 되어도 유지). 따라서 반전은 오직 bin 경계 $(60b^-, 60b)$에서만 가능하며, 이때 $d_{c,b-1} \le d_{c,b}$이면 덧셈 단조성으로 $L_b \le R_b$가 보장된다. 반대로 $d_{c,b-1} > d_{c,b}$일 때 $L_b = +\infty$이고 $R_b < +\infty$이면 $L_b > R_b$인 명백한 비FIFO이며, 둘 다 유한하고 $L_b \le R_b$이면 경계 단조성이 성립한다. $t \mapsto \text{open\_exact}(c, t)$의 약단조성을 앞에 합성하면 전역 FIFO가 성립한다. (보수적으로 `!L_b.is_finite()`일 때 비FIFO로 표시하면 `L_b = R_b = +inf`인 경우도 안전하게 비FIFO 경로로 들어가지만 최적성 손실은 없다.) $\square$

### 정리 R01.3 (`+inf` 가지치기의 최적성 보존 및 흡수 안전성)
1. 모든 $c, t \in \overline{\mathbb{F}}_{64}^+$에 대해 $t \le \text{through}(c, t)$이다. 따라서 임의의 접두 경로의 출구 시각 $t_u = +\infty$이면 모든 후속 확장도 $t_v = +\infty$이며, 어떤 유한 경로($< +\infty$)보다 나을 수 없으므로 `!tv.is_finite()` 가지치기는 모든 binary64 유한 최적 경로를 보존한다.
2. 덧셈 흡수($\text{rn}(t + f_c) = t$, 예: `1e308 + 1.0 == 1e308`)는 약단조성을 깨지 않는다. `Walk` 도메인에서 `(cell, tv.to_bits())` 중복 제거는 동일 셀·동일 시각 상태가 정확히 동일한 미래 도달 집합을 가지므로 최적성을 보존하며, 유한 $\overline{\mathbb{F}}_{64}^+$ 상태 공간에서 무한 루프를 차단한다.
3. 위상적 도달 불가(`h_free[start] == +inf`)와 수치 범위 초과(`h_free[start] < +inf`이나 모든 도달 가능 경로의 binary64 출구 시각이 $+\infty$)는 반드시 구분해야 한다. 후자는 `Unreachable`이나 거짓 `Exact`가 아니라 명시적 범위 오류(`Err("route arrival time overflows finite binary64 range")`)다.

## 4. 최소 반례 및 독립 Rust 검산

- 반례(`B01`): `car_free=[1, 1e308, 59, 1.5e308, 1]`, 셀 1 bin 0 지연 `1e308`, `t0=0`.
  - 기존: `a0 = 1.0 + 1e308 + 1e308 = +inf` → `open_exact(+inf) = NaN` → `NaN > 1e308 == false` → 오분류 `all_fifo = true` → `forward_single_label`이 셀 1을 잃고 `[0,3,4]` `1.5e308 s`를 `Exact`로 인증.
  - 수정 규칙 검산(Rust 실행 확인): `a0 = +inf`, `a_tb = 1e308`, `new_cmp(l > r) = true`, `new_non_fifo = true`.
- 흡수 반례: `1e308 + 1.0 == 1e308` (`zero_progress_safe=true`), 단 `Walk` 중복 제거 필수.
- 1 ULP 경계: `bin(39600.next_down) = 659`, `bin(39600) = 660`.
- Q14 160 s 경계: `((59.0.next_down() + 1.0) + 1.0 + 100.0) - (1.0 - 2^-48) = 160.0`.

## 5. 적용 한계 및 구현 대응

- 한계: 본 정리는 binary64 표현 가능 유한 경로 집합 안에서의 정확성을 다룬다. 모든 합법 경로가 `f64::MAX`를 초과하는 입력에 대해서는 임의의 큰 정밀도(예: 빅플로트) 대체 계산 대신 명시적 범위 오류를 반환한다.
- 구현 대응: `C02`에서 `crates/metroflow-control/src/q10_theory.rs`(`closure_open_exact`, `bin_index_clamped`, `reverse_h_free`) 및 `crates/metroflow-control/src/q10_tdsp.rs`(`open_exact`, `from_expost`, `through_env`, `forward_single_label`, `tighten_incumbent_via_waypoints`, `solve_trip_inner`) 수정.
