# R08 최초 합법 승인과 개입의 비예견성

## Q16 결함 원인 (`v1_qim_road.rs:2088`)
Q16은 후보 수집 루프(신호·공간·예약·`fair_share`·`cycle_guard` 이전)에서 `HoldRule`을 검사해 차량을 제외했다. 그 결과 차량 `26702`(`149→113`, offset `3`)는 `40191.25 s`에 여유 `4.592083455756747 m < 5.0 m`로 진입이 불가능했는데도 보류됐다(`HOLD_INELIGIBLE`, `D03_N01`).

## Q17 합법 개입의 조작적 의미론
1. **접두 상태**: 각 격자(`1.25 s`, `0.625 s`)에서 `40192.0 s` 직전 마지막 완전한 엔진 경계(기존 `40191.25 s` 검증 필요). 접두 이후 무개입 재개와 0초부터 무개입 실행이 모든 공통 관측에서 비트 일치해야 한다(`PREFIX_DIVERGENCE`, `D03_N07`).
2. **부작용 없는 읽기 전용 승자 판정 `W(state, cands)`**:
   - 경로 1(경합 저장 공간 `fair` 분배): 각 목적 셀 `j`의 미처리 경합 집합에서 `space[j]`, `free[j]`, `send_of(i) > 0`, `cycle_guard::would_violate`, 현재 `share` 값을 **읽기만** 하여 다음 1순위 합법 승자 `w*`를 결정한다. `s.cells[].share`, `space[j]`, `position[i]`, `debt`, `holes`, `incoming`을 일절 변경하지 않는다.
   - 경로 2(비경합 `whole-footprint`): 신호, `free[j] > 1e-13`, `space[j] + QIM_SPACE_EPS >= fp`, `!cycle_guard::would_violate`를 통과한 직후 첫 쓰기 직전이 승인 시점이다.
3. **최초 승인 직전 보류(Lean `r08_insufficient_space_never_held`, `r08_loser_never_held`, `r08_after_commit_never_held`)**:
   - 활성 창 `[40192.0, release_t)` 내에서 `w*`가 `D ⊆ U`의 규칙 `(vid, offset, from, to)`와 일치할 때만 `HoldHeld`를 기록한다.
   - 보류된 선두는 큐 `position[i]`에 머물러 후속 차량 추월을 차단(`FIFO_OVERTAKE == 0`, `D03_N05`)하고, `share`·`space`·`debt` 갱신 없이 미처리 후보로 재경합한다(한 사건당 최대 `|D|`회).
   - 보류된 적 없는 `space < req` 후보나 경합 패자는 절대 보류되지 않으며(`HOLD_INELIGIBLE`, `HOLD_NOT_WINNER`), 예약/채무 확정 후 보류는 불가능(`HOLD_AFTER_COMMIT`), 다른 경로 오프셋 보류는 거부(`HOLD_WRONG_OCCURRENCE`).
4. **해제 및 미발동**: 주 해제 목표 `t_rel = 40202 + 19.592083455756747 / 5 = 40205.91841669115 s` 이상인 첫 합법 경계에서 신규 경합 전에 해제(`HOLD_EXPIRED`, `D03_N06`). 해제 전 기회가 소멸하면 미발동(`fired_mask` 미포함)으로 기록한다.

- 난수 소비·비예견성: `METROFLOW_QIM_HOLD_RULES` 판정은 사전 동결된 `D` 키와 현재 분기 상태만 읽는다. 미래 사실 진입 시각(`40194.94055087716 s` 등)은 절대 입력하지 않는다.
- 문헌: Tampere et al. (2010) 1차 노드 모형의 공급 배분 우선권, Halpern (2015) 반사실 개입 변수 분리.
