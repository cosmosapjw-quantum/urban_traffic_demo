# R05 승객별 대기와 동일 공급량의 비교

## 1. 모집단 고정과 원장 정의

대중교통 서비스 평가의 기본 단위는 고유 `request_id`로 식별되는 **전체 요청 승객 모집단**이다(`feeder_2160`: `n = 30,020`, 방향·기점·종점·출발 슬롯 고정).
- 승객 $i$의 상태는 하루 종료 $T = 86,400\text{ s}$(및 배출 확인 $T_d = 108,000\text{ s}$)에서 상호 배타적 6분류 중 하나다: `ST_DONE`, `ST_WAITING`, `ST_ONBOARD`, `ST_MOVING`, `ST_STRANDED`, `pending/not_released`.
- **문전 간 시간** (`door_to_door_s`, `ST_DONE` 한정): `complete - release`.
- **미완료 포함 대기 시간** (`wait_incl_unfinished_s`, `v1_qim_mm.rs:1694-1699` 정확 일치):
  $$W_i(T) = \text{wait}_i + \mathbb{I}[\text{status}_i = \text{ST\_WAITING}] \cdot \max(0, T - \text{stop\_t}_i)$$
  대상은 `ST_DONE | ST_STRANDED | ST_WAITING | ST_ONBOARD | ST_MOVING`로 방출된 모든 대중교통 승객이다.
- **분위수 정의** (`v1_qim_mm.rs:1414-1422` 정확 일치): 유한 값만 정렬한 배열 $x_0 \le \dots \le x_{n-1}$에 대해 0-기반 인덱스 $\text{round}((n-1) \cdot p)$를 사용한다(`P95`: $p = 0.95$). **단, Q15 감사 불변식**: 평가 대상 모집단에 비유한(`NaN`/`±Inf`) 값이 존재하면 조용히 `retain(is_finite)`으로 제거하지 않고 실패로 보고한다.
- **정류장별 실패 계수**: `persons_denied_at_least_once`, `persons_replanned`, `stranded_by_reason` (`no_itinerary_left`, `replan_limit`), `unfinished_by_state` (`waiting_after_denial`, `waiting_without_denial`, `on_board`, `walking`, `stranded_no_itinerary_left`).

## 2. 정리 R05.1 (총 대기시간 = 대기 인원 수 적분, 이중계수 금지)

방출된 모든 대중교통 승객 $i \in \{1,\dots,N_{\text{rel}}\}$가 정류장 대기 상태인 시간 구간들의 유한 서로소 합집합을 $A_i = \bigsqcup_{m} [s_{i,m}, e_{i,m})$라 하자(정류장 도착부터 탑승 또는 막차 포기로 `ST_STRANDED` 전이 시점까지; 미완료 대기는 $e_{i,m} = T$로 절단). 시점 $t \in [0, T]$의 대기 인원 수는 $Q(t) = \sum_{i=1}^{N_{\text{rel}}} \mathbb{I}[t \in A_i]$이다. 모든 $A_i$가 가측(유한 구간 합집합)이고 비음이므로 푸비니/토넬리 정리에 의해:
$$\int_0^T Q(t)\,dt = \int_0^T \sum_{i=1}^{N_{\text{rel}}} \mathbb{I}[t \in A_i]\,dt = \sum_{i=1}^{N_{\text{rel}}} \int_0^T \mathbb{I}[t \in A_i]\,dt = \sum_{i=1}^{N_{\text{rel}}} |A_i \cap [0, T]| = \sum_{i=1}^{N_{\text{rel}}} W_i(T).$$
- **이중계수 차단 규칙**:
  1. 환승 대기 구간 $[s_{i,2}, e_{i,2})$는 승객이 두 번째 정류장에 도착해 `ST_WAITING`에 진입한 시각부터만 계상하며, 첫 노선 대기나 차내 체류와 겹치지 않는다.
  2. `ST_STRANDED` 승객의 대기는 stranding 확정 시각까지만 누적하며 이후 $T$까지의 시간은 더하지 않는다(코드 `status == ST_WAITING` 조건과 일치).
  3. 정류장별 탑승 거절은 `denied` 횟수 및 `waiting_after_denial`로 분리해 대기 장소 이동(정류장 A->B 전환)이 총 대기 축소로 오인되지 않게 한다. □

## 3. 생존자 편향 반례 (`4,813` vs `30,020`)

`B02` 기준선(`controls.tsv`)의 `feeder_2160` `mixed_closure_legacy_off`는 완료자만 집계하면 다음과 같은 거짓 개선 착시를 만든다:
- `mixed_closure` (`causal` 방어, **30,020 / 30,020 완료**): `door_to_door_s` 평균 `6564.94 s`, `P95 = 17032.80 s`, `max_wait = 21347.41 s` (1.25 s 격자).
- `mixed_closure_legacy_off` (방어 해제, **4,813 / 30,020 완료**, `11,102` 잠김, `16,927` 미진입): 완료자 `4,813`명만 보면 평균 `6158.35 s`, `P95 = 14400.11 s`로 더 낮아 보이지만, 전체 `max_wait = 60750.92 s`이고 `28,029`명이 `108,000 s`까지 영구 봉쇄된다.
- 따라서 **필수 규칙**: 완료율 `30,020 / 30,020`이 깨졌거나 `locked_end > 0`, `pending_end > 0`, `stranded > 0`인 조건은 `P95`/평균 개선 후보에서 즉시 실격 처리한다.

## 4. 동일 공급량 비교 계약과 `bus_detour` 허용성

**고정 불변 공급량 (`feeder_2160`)**:
- 운행 편수 `2,160`회, 차량 좌석 용량 `capacity`, 정류장 목록, 예정 시간표(`sched`/`dep`), 물리 도로 용량, 수요 `30,020`명, `mixed` ROW(`transit_row = off`), 폐쇄 `s65_197` (`3122, 3123`, `[25200, 36000) s`), seed를 모두 고정한다.
- **허용되는 동일 공급량 개입**: `v1_qim_mm.rs`가 이미 지원하는 사전 고지 폐쇄 기반 정류장 간 **법적 우회(`bus_detour`)** — 출발 시각 $d$가 폐쇄 구간과 겹치는 구간(`[폐쇄 시작 - 예정 소요, 폐쇄 종료)`)에 한해 같은 두 정류장 사이 법적 도로 셀열(`art-01-f` leg 7 및 `art-01-b` leg 7, 우회 `510.9 m / 55.44 s` vs 원 경로 `385.0 m`)로 운행한다.
- **금지되는 허위 개선**: 수요 축소, 버스 추가 투입, 좌석 증대, 전용차로(`dedicated` ROW)로의 대체(별도 대조군에만 사용), 일반 차량으로의 대기·미진입 전가, 시간 지평 연장으로 일일(`86,400 s`) 지표 대체.
- **개선 판정 기준 (신규)**: 양 격자(`1.25 s`, `0.625 s`) 모두에서 `30,020/30,020` 완료·`0` 잠김/미진입/보존/FIFO 위반·`on_road_end <= 6`·`drain_108000 = 0`을 유지하고, 동시에:
  - `door_to_door_s.p95 < 17032.804115` (`1.25 s`) **AND** `< 17023.017332` (`0.625 s`),
  - `wait_incl_unfinished_s.max < 21347.412932` (`1.25 s`) **AND** `< 21344.912932` (`0.625 s`).
  개선이 입증되지 않거나 타 집단 기아가 발생하면 기본 활성화를 금지하고 정직하게 미해결로 남긴다.

## 5. 적용 한계와 구현 대응

- `bus_detour`는 사전 고지된 폐쇄(`[start - sched_span, end)`)에만 적용되며 돌발 미고지 폐쇄는 포함하지 않는다. 또한 경계 직전 출발 버스가 폐쇄 시작 후 셀 `3122/3123`에 도달하는 경계 효과는 `C06`에서 직접 계측한다.
- 구현 대응: `C06` (`v1_qim_cycle_guard.rs` 보류 원인 계측, `v1_qim_mm.rs` `bus_detour` 검증 및 `TRIP_CAUSES`/`TRIP_TABLE` 비캐시 대조, 양 격자 12-arm + 4-drain).
