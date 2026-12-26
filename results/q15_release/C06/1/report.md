# C06 1 PASS

## 판정

- 질문과 범위: `v1_qim_cycle_guard.rs`에 직렬화 외 읽기 전용 보류 해제 계측(`resolved_road_holds`, `resolved_source_holds`, 누적/최대 지속시간)을, `v1_qim_mm.rs` `quantiles`에 `nonfinite_dropped` 노출을 추가하고, 동일 공급량(`2,160`편·좌석·정류장·시간표·혼용 ROW·수요 `30,020`명 고정) 사전 고지 폐쇄 `bus_detour`(`art-01-f`/`art-01-b` leg 7, `[25161.504, 36000) s`, 오라클 위반 `0`)를 양 격자(`1.25 s`, `0.625 s`)에서 5+1 기준 조건 및 `108,000 s` 배출과 함께 캐시 없이 검증했다.
- 핵심 결과:
  - **필수 안전 게이트 전원 통과**: `mixed_closure`(기본 안전 경로) 양 격자 `30,020/30,020`, `stranded=0`, `locked=0`, `pending=0`, `cons_viol=0`, `fifo_viol=0`, `nonfinite_dropped=0`, `on_road_end=6`, `108,000 s` 잔여 `0`. 진단 출력(`TRIP_TABLE`/`TRIP_CAUSES`) 비침습성 비트 일치 확인(`d39ace7f6ea80fd2`, `e324be7024b5bfb5`, `bus_detour` ON/OFF `bba8e890d44dee02`).
  - **음성 대조(`mixed_closure_legacy_off`) 재현**: 양 격자 `4,813/30,020`, `locked=11,102`, `pending=16,927`, `max_wait=60,750.92 s`, `108,000 s` 잔여 `11,102`.
  - **동일 공급 `bus_detour` 과학적 판정 (미승격·정직 보존)**:
    - 실제 발동 `3`건(`art-01-f` 1, `art-01-b` 2; 상류 혼잡 지연으로 72회 예정 중 69회가 `36,000 s` 재개 후 leg 7 진입), `CycleGuard` 보류 대폭 감소(`38,943 -> 25,405` coarse, `103,586 -> 26,865` fine), `max_wait` 양 격자 엄격 개선(`-12.16 s` coarse, `-18.78 s` fine).
    - 그러나 `door_to_door_s.p95`는 양 격자 모두 소폭 악화(`+21.17 s` coarse `17053.970752`, `+47.57 s` fine `17070.591130`; 평균 `+71.65/+60.09 s`, 승용차 평균 `3558.56 -> 3562.15 s`). 혼용 도로의 우회 거리 증가(`+121.09 m`/건)와 합류 스필백 때문이다.
    - 따라서 `ACCEPTANCE_KO.md` §2에 따라 `bus_detour`를 기본 활성화하지 않고 `UNRESOLVED_NOT_PROMOTED`(opt-in 연구 기능)로 보존하며, 안전한 `causal-scc-pigeonhole-v1` 기본값을 유지한다.
- 다음 준비 노드: `C08`.

## 재현

- 산출물: `results/q15_release/C06/1/service.tsv` (`d52671472abf5eba3a0e584af53d99a0daf56357ad3cd456342eea6eff3a09ac`), `results/q15_release/C06/1/drain.json` (`d958d41ecef2d32eaf08fb61bdf1f3c7f49d8117228fd6278dc463b9b651dcc1`)
- 단위/게이트 시험: `snapshot`/`cycle_guard` 19/19, `q14_cycle_guard` 2/2, `q14_gate` 10/10.

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|C05|1|2437b88357b7d304c03eac43ed4f898db3b76a144f35bdec6358601c30aebd75|transition.json f4a7d72dadd099d925f391e90740bb31fd48c3c9b4eaf5fa43bcffe042f4b370|
