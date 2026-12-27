# R08/2 최초 합법 승인과 개입의 비예견성 (`v1_qim_road.rs` 완전 대응)

## R10 반증 검토 반영 (B2, M1, m2)
1. **선행 불변 갱신 (개입 전 동일 실행)**:
   - `qim_anchor_settle`(`debt`/`debt_epoch`/`src_debt`/`src_debt_epoch`) 및 `qim_mature_until`(`space[j]`/`mat_ptr[j]`)을 무개입과 동일하게 먼저 실행한다.
   - `cands` 수집 단계에서 `HoldRule`로 선제 제외하지 않는다(기존 `v1_qim_road.rs:2088` 결함 제거; 구판은 `METROFLOW_QIM_HOLD_MODE=legacy_q16_precand` 진단 전용).
2. **경로 1 — 경합 저장 공간 `fair` 분배**:
   - 경합 진입 조건: `ks.len() >= 2 && sum(el[k].3) > space[j] + QIM_SPACE_EPS` (`QIM_SPACE_EPS = 1e-9`).
   - `causal == true`이면 소스 후보는 `fair` 경합에서 제외(도로 간 경쟁만 참여), `causal == false`이면 `src_share` 포함. 소스 진입 시 `receive[j] > 0`, `free[j] > 1e-13`, `causal_road_rates` 잔여 용량(거절 사유 5) 그대로 적용.
   - 허용오차·동률: `free[j] > 1e-13`, `share` 동률 `1e-12`(기존 반복 순서 보존).
   - **부작용 없는 읽기 전용 승자 선택 및 `wsum` 규칙(동결)**:
     - 로컬 `(temp_room, temp_done, temp_share, temp_src_share)`에서만 진행하며 다음 1순위 합법 승자 `w*`(`room + QIM_SPACE_EPS >= fp`)를 구한다.
     - `w*`가 활성 창 `[t_win_start, rule.release_t)` 내 `HoldRule`과 일치하면 `HoldHeld`를 기록하고 **`w*`를 이번 경합 집합 `ks`에서 제거(나머지 미보류 경쟁자만으로 `wsum` 재계산)**해 다시 읽기 전용 선택한다. 이로써 보류된 차량이 보류 때문에 `+wt/wsum` 부당 우선권 크레딧을 얻거나 `share`·`stats.repeat_blocked`를 오염시키지 않으며, `w*`는 큐 `position[i]`에 남아 후속 추월을 차단한다(`FIFO_OVERTAKE == 0`).
     - 미보류 승자가 확정될 때만 `share`/`src_share` 및 `stats.repeat_blocked = true`를 실제 기록한다.
3. **경로 2 — 비경합 `whole-footprint` 경로**:
   - `!c.road_busy(anchors)`, `send_of(i) > 0`, `j = Some(dest)`(`j == None` 네트워크 출구는 도로→도로 `HoldRule` 대상 아님), `free[j] > 1e-13`, `space[j] + QIM_SPACE_EPS >= fp`, `!cycle_guard::would_violate`를 전부 통과한 직후, 최초 쓰기(`space[j] = (space[j] - fp).max(0.)`, `position[i] += 1`, `debt`, `holes`, `incoming`) **직전**에만 `HoldRule`을 검사한다.
   - `space < req` 후보나 경합 패자는 절대 보류되지 않는다(`HOLD_INELIGIBLE`, `HOLD_NOT_WINNER`).
4. **규칙별 래치 및 해제 시각**:
   - 상태 전이: `unfired → held(first_hold_s, hold_checks >= 1) → released(first now >= release_t)` 또는 `expired_unfired`. `first_fired_count <= |D|`와 반복 대기 확인 횟수 `hold_checks`를 엄격히 분리한다.
   - 해제 시계: `v1_qim_road.rs:2658-2674`와 동일하게 `rule.release_t`를 `future`에 삽입해 슬랩 내 사건 시계에서 `now >= rule.release_t` 첫 합법 경계에 해제한다(`HOLD_EXPIRED`).
5. **격자별 접두 경계 및 확장 규칙 (`CAUSAL_KO.md:20`)**:
   - `1.25 s` 격자: `32153 * 1.25 = 40191.25 s`.
   - `0.625 s` 격자: `40192.0 s` 직전 **마지막 완전 경계는 `64307 * 0.625 = 40191.875 s`**이다(Q16은 `40191.25 s` 사용). `C07`에서 `40191.875 s`와 `40191.25 s` 양쪽의 접두 일치 및 `[40192, 40202)` 진입 결정을 대조하고, `40191.875 s`를 정본 `fine` 접두로 채택한다(차이 발생 시 원인 보고).
   - 만약 `[40192, 40202)` 진입 차량 중 최초 승인이 `40192.0 s` 이전에 발생했거나 접두에서 `P=true`이면, 해당 최초 승인을 포함하도록 접두와 창을 확장해 별도 보고한다.
- Lean 범위: `r08_{insufficient_space,loser,after_commit,expired}_never_held`는 부울 전제조건 핵심만 증명하며 읽기 전용 경합 재선택·FIFO·비예견성·결정성은 `C07` Rust에서 검증한다.
