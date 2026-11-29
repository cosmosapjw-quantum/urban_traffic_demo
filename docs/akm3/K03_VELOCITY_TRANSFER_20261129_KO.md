# AKM3 K03: 실제 속도 전달과 물리 정차 게이트

2026-11-29. 정본 PLAN.json v3.0.0, parent 0853959460f62adf63c519f9ca78e064f36b9508. R01–R10/C01–C10 순서. 연구 범위 한정 완료, 새 일반 네트워크 모형은 채택하지 않는다.

## 이론
R03–R07에서 실제 속도 v와 목표속도 W를 구분한다. x'=v, v'=clip((W-v)/tau,-b,a), tau,a,b>0, W,v0>=0. 포화 구간의 지속시간은 max(0,(abs(W-v0)-cap*tau)/cap), 이후 정확한 지수 이완. 거리 적분을 expm1 및 작은 인수 급수로 안정화한다. 자율 Lipschitz ODE의 유일성에서 동일 환경의 분할 semigroup을 얻는다. 서로 다른 환경의 접합에서 실제 속도를 carry하되 가속도는 유한한 jump를 가질 수 있다. 가속도 연속 정리는 아님.

물리 정차 게이트: F(t)=D(t)+v(t)^2/(2b), F'=v(1+v'/b)>=0. 초기 제동 가능성 L>=v0²/(2b). 자유 이완 중 F=L의 root에서 제동을 시작하여 t_b=v_b/b 뒤 정차. v=0의 실제 정차 이후에만 readiness를 허용하고 quota 및 receiving credit이 있을 때 take한다. W=0인 유한 도달거리, asymptotic unreachable, braking infeasible, zero length를 구분. 정확 산술로 제동 샘플 2312, 단조성1836, credit4844 검산. R02 원전은 맥락과 용어 확인용, 외부 모형 정리의 무조건 전용 없음.

실제 네트워크 시험은 entry 시 U*p를 동결하고 모든 실제 링크 말단을 의무 정차 위치로 둔 별도 모형 akm3-k03-frozen-entry-physical-stop-v0. 이것은 임의 junction이나 동적 K02 feedback과 동치가 아니며 수치적 분할 경계에 정차를 추가하자는 뜻이 아니다. 단일 차량 충돌 기하 검증도 아니다. G05 shared credit/mark transport의 기존 소비 경로에 optional hook을 붙인다. 기본 P1 및 기존 K02 모형 변경 없음.

## 고정 시험과 결과
76 local routes, 264 legs, 8 limit cases (3 reached, 4 unreachable, 1 infeasible), 18 network arms = pulse/incident merge/clear merge × P1Pre/GateStop × dt .0625/.125/.25 s. L, demand, horizon, quota, storage 고정. Local max split time 6.302514066192089e-12 s, speed 4.440892098500626e-14 m/s, carry jump 0, reset jump max 7.023190471009759 m/s, reset time delta max 3.332219389905461 s. Parent stop-hold-restart 4개, hold 12s. Max relative distance residual 1.0237499736831524e-12. Fine pulse P1 mean 13.421875s vs gate 17.609375s, marked W1 4.1875s. Gate adjacent/coarse pulse W1 .015625s. All 9 P1 drain and all 3 gate pulse drain. No gate merge arm drains by 900s.

| merge | dt(s) | completed / released vehicle-equivalent | resident |
|---|---:|---:|---:|
| incident | .0625 | 288.834375/300 | 11.165625 |
| incident | .125 | 288.428125/300 | 11.571875 |
| incident | .25 | 287.8/300 | 12.2 |
| clear | .0625 | 289.125/300 | 10.875 |
| clear | .125 | 288.8375/300 | 11.1625 |
| clear | .25 | 288.11875/300 | 11.88125 |

No pending in these cases. Fine merge P1 both 300/300. No complete-distribution W1 for censored merge (null, not imputed). Gate completed-only age is censored. Conditional finite DAG liveness does not prove drainage by 900s; this run does not establish ultimate completion. Distinct model, not a repair of K02 absorbing state. Local characteristic retained; network decision BOUNDED_P1_FALLBACK, selected akm2-p1-conditional-marked-clock-eta8-v0, candidate_selected=false.

## 구현 및 독립 검증
Rust velocity_transfer.rs and marked_transport/k03.rs, existing marked_transport.rs and g08.rs optional hooks; native k03 CLI. Python frontend only displays native receipts; explicitly named Python independent oracle is not runtime fallback. Decimal60 roots for 264 local legs and independent greedy credit/calendar replay of all 9 gate networks with 123228 admissions,136227 takes,152880 cell ticks,315 samples. All18 mass/mark ledgers,9 P1 exact K02 comparisons,12 marked-arrival comparisons,8 typed limits. Local arrival error max 2.0754953311552526e-11s, gate 5.53228574062814e-11s, p max 1.1102230246251565e-16, tick ambiguity0, min true arrival-to-due slack 7.894751163917135e-08s. G08 and K02 raw byte-identical with optional hooks; K03 raw and summary and R07 exact replay identical. Rust tests native346+2 ignored/headless94/control4, frontend6 pass. No full CI or original city run.

## 실제 동일 물리 비용
Fine incident gate, 3 paired runs direct/cache, all 6 identical physical and event-journal digest (excludes work metadata) fdc6ddc900642942d2e0519ac8ec4b153a058032317566840d849ec25017cb05. Four slots per cell keyed by exact p bits and speed in fixed context. Requests30487, hits4754, solves30487→25733, probes1310941→1106519. Direct/cached medians .075028991/.066044277s, ~1.136x in this specific run. Peak rows3239 both. Includes run, journal, final ledgers, excludes digest serialization. No claimed SIMD, allocator census, tick percentiles, parallel scaling or 24h projection. Matrix 1.48s maxRSS1076104KiB; benchmark process 1.68s maxRSS270032KiB; AS8GiB. Raw 84091736 bytes triggers GitHub recommendation warning but accepted; keep evidence immutable; compact/stream future journals. Native subagent unavailable, direct research plus independent oracle. C01 log whitespace check repaired without scientific change.

## 재현 및 다음 노드
Artifacts: artifacts/akm3_k03_velocity_transfer_20261129/. Native `metroflow native k03 matrix`, `metroflow native k03 summary RAW`, `metroflow native k03 bench`; independent C09 and exact R07 receipts. K03 VERIFIED_SCOPED attempt1/2; not a release. K04 investigates common physical spatial limit, source/receiving supply and ready-front consistency, no artificial stop per refined cell, same marked demand and physical storage/quota. Do not silently adopt failed gate or rejected K02 closure. Original V03 BLOCKED_UNCHANGED, 0 new original transport ticks, no release acceptance. No automatic next execution.
