# R06 주행 중 경로 변경의 효과와 불확실성

## 1. 대상 모집단과 인과 짝지음

별도 Q09 connected `closure0` 실험(폐쇄 셀 `3116, 3117`, `[25200, 36000) s`, `route_update=60`, `route_gap=300`, `info_latency=60`, `route_abs=60`, `route_rel=0.15`, `route_max=2`, `policy_seed=7`)에서 동일 외생 수요·입력을 짝지어 고정, 출발 시만 변경, 기존 주행 중 ON/OFF, 수정 주행 중 ON/OFF를 비교한다.
- **전체 외향 집단**: `n = 28,613`건 (`OutwardCarTrip`).
- **첨두 폐쇄 노출 집단**: `orig_mask != 0` 이고 `release in [25200, 36000)`인 `n = 8,433`건 (`peak_exposed()`).
- **정보 인과성 제약**: 시각 $t$의 모든 재탐색 결정은 `info_latency = 60 s` 이전에 관측 가능했던 자료만 사용한다(`t - info_latency` 이전).
- **비용 분해** (`q10_theory.rs:38-68` 정확 일치):
  - 도로 비용(일일 절단): $c_i = \max(0, \min(\text{exit}_i, 86400) - \text{offer}_i)$ (`is_horizon_censored()`일 때 별도 표시).
  - 출발 전 대기 `pre_offer_wait_s = max(0, offer - release)` 및 하차 후 보행 `post_exit_s = max(0, complete - exit)`는 별도로 보고해 도로 비용 절감이 대기 전가로 왜곡되지 않게 한다.

## 2. 정리 R06.1 (개별·집단 후회비용 구간 및 엄격한 개선 인증)

정책 $p$ 하에서 실현 도로 비용이 $c_i \in [c_{i,\text{lo}}, c_{i,\text{hi}}]$이고 `R03`의 사후(ex-post) 최적 경로 비용이 $b_i^* \in [L_i^*, U_i^*]$로 인증됐다 하자.
1. **개별 후회비용 구간** (`q10_theory.rs::trip_regret_interval`):
   - 도달 불가(`!L_i*.is_finite() || !U_i*.is_finite()`)는 `reachable = false, NaN`으로 두고 **절대 0으로 치환하지 않는다**.
   - 도달 가능하고 `is_horizon_censored() == false`이면:
     $$r_i \in [\text{next\_down}(\max(0, c_{i,\text{lo}} - U_i^*)),\; \text{next\_up}(\max(0, c_{i,\text{hi}} - L_i^*))].$$
   - 일일 지평 절단(`censored == true`)이면 상한 $r_{i,\text{hi}} = +\infty$로 두며 유한 절단 비용과 구분한다.
2. **집단 평균 후회비용** (`outward_mean_regret`): 기대 ID 집합과 정확히 1:1 순서·집합 일치, 중복·누락·도달 불가 0건 검증 후 외향 반올림으로 `[L_p, U_p]`를 산출한다.
3. **두 정책의 차이 구간 및 엄격한 우위 판정** (`compare_policy_intervals`):
   후보(`cand`)와 대조(`ctrl`)의 집단 평균 후회비용이 각각 $[L_{\text{cand}}, U_{\text{cand}}]$, $[L_{\text{ctrl}}, U_{\text{ctrl}}]$일 때, 차이 $\Delta = \mu_{\text{cand}} - \mu_{\text{ctrl}}$는 반드시 $[L_{\text{cand}} - U_{\text{ctrl}},\; U_{\text{cand}} - L_{\text{ctrl}}]$에 포함된다.
   - `ProvenReduction` $\iff U_{\text{cand}} < L_{\text{ctrl}}$ (엄격 부등식; 구간의 겹침이나 등호는 모두 `Inconclusive`).
   - `ProvenRegression` $\iff U_{\text{ctrl}} < L_{\text{cand}}$.
   - **주의**: 이 구간은 탐색 예산에 따른 **최적성 불확실성 구간**이지 통계적 신뢰구간(CI)이 아니다. □

## 3. 기존 기준선 해석과 반례 (`B02 controls.tsv`)

|정책|외향 평균 후회비용 구간 (s)|첨두 구간 (s)|출발 변경|주행 중 변경|해석|
|---|---:|---:|---:|---:|---|
|`fixed`|`[4688.338, 4725.345]`|`[7217.965, 7291.340]`|0|0|기준선|
|`spillback_enroute_off`|`[4688.401, 4725.229]`|`[7222.304, 7296.284]`|13|0|주행 중 전환 없음, `fixed`와 구간 중첩(`Inconclusive`)|
|`spillback_enroute_on`|`[4688.401, 4725.229]`|`[7222.304, 7296.284]`|13|**0**|전환 0건 -> 효용 주장 불가(`2442/28613` 미결)|
|`uncontrolled_q08_enroute_on`|`[5600.820, 5675.561]`|`[8433.481, 8545.674]`|10,634|30,929|`U_ctrl < L_cand`로 확실한 **악화(`ProvenRegression`)**|

- **동일 출발 고정 실험 vs 전체 정책 효과**: `uncontrolled_q08_enroute_on`은 출발 변경이 `10,634`(vs OFF `10,710`)로 달라 내생적 출발 효과가 섞여 있다. 따라서 주행 중 재탐색만의 인과 효용은 **동일 출발 결정을 고정한 짝 비교**와 **전체 정책 효과**를 분리해 보고한다.
- **전환 0건 금지 규칙**: `enroute_switches == 0`인 후보는 어떤 경우에도 주행 중 재탐색 개선으로 승격할 수 없다.

## 4. 승격 계약 (R06 -> C08 -> R10)

후보 수정 주행 중 정책이 기본 활성화되려면 다음이 **모두** 필요하다:
1. 본 도시 `closure0`에서 실제 `enroute_switches > 0`.
2. 동일 출발 조건에서 외향 및 첨두 후회비용 모두 `U_cand < L_off` (`ProvenReduction`).
3. 전체 정책 비용 및 `C06`의 5조건 안전성(잠김/미진입/보존/FIFO 위반 0, 버스 서비스 비악화), `1t == 8t` 및 재시작 `switch` 이력 결정성 충족.
4. 위 중 하나라도 불충족(`0` 전환, `Inconclusive`, 악화)이면 기본 경로를 `fixed` 또는 검증된 출발 전용으로 유지하고 후보는 명시적 opt-in 연구 모드로 격리한다.

## 5. 적용 한계와 구현 대응

- 미결 폭(`U - L`)이 커서 `Inconclusive`가 나올 경우, 이를 정책 실패나 통계적 무유의성과 혼동하지 않고 예산 증대 재인증(`C04`) 대상으로 분류한다.
- 구현 대응: `C08` (`v1_qim_adaptive_route.rs` Gate A/B/C 탈락 및 전환 카운터, `closure0` 및 `diamond9` 대조, `switches.tsv`, `policy.json`).
