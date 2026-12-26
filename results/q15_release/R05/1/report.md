# R05 1 PASS

## 판정

- 질문과 범위: `feeder_2160` 전체 요청 승객(`n = 30,020`)의 대기 지표·분위수 정의, 푸비니 정리 기반 총 대기시간=대기 인원 적분 동치성(이중계수 차단), 생존자 편향 반례, 동일 공급량 `bus_detour` 허용성 계약을 증명·고정했다.
- 핵심 결과: 정리 R05.1(서로소 대기 구간 합 = $\int_0^T Q(t)\,dt$), `P95` = 정렬된 `door_to_door_s`의 `round((n-1)*0.95)`, `wait_incl_unfinished_s`의 `ST_WAITING` 절단 규칙(`v1_qim_mm.rs:1694-1699` 일치) 및 비유한 값 조용한 제거 금지.
- 반례: `mixed_closure_legacy_off` 완료자 `4,813`명만 집계 시 `P95 = 14400.11 s`로 착시 개선(실제 `11,102` 잠김, `16,927` 미진입, `max_wait = 60750.92 s`, `drain = 28,029`).
- 한계: `bus_detour`는 사전 고지 폐쇄(`[start - sched_span, end)`)에만 적용. 다음 준비 노드: `R06`.

## 재현

- 산출물: `results/q15_release/R05/1/service.md` (SHA-256 `a0ee2f74d39392083e21886debb5d05069438c8129879838c380ccc9bf71d62b`)
- 구현 대응: `C06`(`v1_qim_cycle_guard.rs`, `v1_qim_mm.rs`, 양 격자 12-arm + 4-drain)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|R04|1|18892c4fb947b7fbab4888a08f24a9b5184ae10e101d357e4a7507353756e5e6|trap.md 81d10fe483403fe9ff49b114d08721d1e04832b0d369100d41c082b1e432d4c5|
