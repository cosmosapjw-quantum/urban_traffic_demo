# C02 1 PASS

- `TripRestart`를 `metroflow.trip_restart.v3`와 태그드 `WireBound`(`finite`/`unbounded_upper`/`unreachable`/`arith_failure`, JSON `null` 금지 및 `v3` 내 명시적 `null` 거부)로 교체하고 유한 구판 `v2` 읽기 호환을 유지했다.
- 디버그·릴리스 양쪽에서 새 OS 자식 프로세스 파일 왕복 재개가 RAM과 비트 단위로 동일한 `Exact`, `1e308`, `[0, 2, 1, 3, 4]`를 반환했고 독립 완전열거(`[0, 2, 1, 3, 4]` 유한 `1e308`, `[0, 1, 3, 4]` 오버플로 오류)와 일치했다.
- `q13_budget` 3/3, `q14_review` 7/7, `q15_c02_overflow` 6/6, `q16_c02_restart_wire` 2/2 양 빌드 통과.
- 선행 커밋: `ef5a315bc7537af4a4c7f1d6285d4ceeca1b5b15`, `q10_tdsp.rs` diff SHA-256: `fa8498156c2465112609e6e513d3da29e67614c4c6e61837bb5eee1966fcec53`.

Q16-PARENTS C01@1@0876229b6c63f0033bd7d4d5aba5aba7d161a224eb3f178727173b3212fa0b0c
Q16-AUDIT 969ef05622de597ef3420e65054fe9194cfd18a7b8045048db1b84c114255517
