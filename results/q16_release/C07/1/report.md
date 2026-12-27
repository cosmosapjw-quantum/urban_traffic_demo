# C07 1 PASS

- 순수 Rust 12-간선 시간순 관측기(`crates/metroflow-rust/src/v1_q16_causal.rs`)와 합법 `HoldUntil` 제어 훅 및 `--resume --drain-to` 경로를 `QIMSTAT5` 직렬화 바이트 외부에 구현하고(기본값 비활성), `feeder_2160` 혼용차로 폐쇄(`cycle_guard=off`) 두 격자(`1.25 s`, `0.625 s`)에서 `40191.25 s` 공통 엔진 경계 접두와 `0..40500 s` 12-간선(`113->589` 포함) 전·후 이력을 복원했다.
- 양 격자 모두 `crosscheck_ok=true`, `dropped_snapshots=0`, `boundary_ambiguous_count=0`, `P_B(40191.25)=false`(`p_b_true_flips=0`, `B_113=14.592083 m`, `B_589=41.862233 m`), 관측기 ON/OFF 및 `resume(40191.25)->86400` 대 연속 실행 비트 일치를 확인했다.
  - coarse(`1.25 s`): `40191.25=f80d1e2c7254fb4261fe92ed24c522301d112f8e01a07e11038824613c62974f`, `40500=63468af263ff158c5e1c5373f53da584f0891f36ab4dc89792013c5bcd8f3e46`, `86400=27317f98858e9e833471423b220fc9ef1f3bae171f28df7b04c8e77d02330b16`
  - fine(`0.625 s`): `40191.25=49d9e9bcad8cc2afc071855691aa0b14cd6822406e2dac007259cec3125889bf`, `40500=55556476abc27dbb65a31210ccd603e36a680fc8981c8bbeef3e84c26264d6c5`, `86400=215ac345d4aedaeefa41935da4e4cd52fc8e1e22fdefae7a5b3b2b582f101acb`
- **핵심 물리 발견(두 격자 비트 동일)**: `P_B` 최초 `false->true` 전이는 `40199.773282028014 s`(`u6`: 차량 `6870`, `3464->589`, `B_589: 6.862233 -> 1.862233 m < 5.0 m`, 이미 `B_113=9.592083 m < 12.0 m`)로 `Q15` `P_H0` 시점(`40201.901065110374 s`, Phase `0` `113` 반환 파동 성숙 `A_113: 4.592083 -> 9.592083 m`, `26923` Phase `1` 합류 이전)보다 `2.127783 s` 앞서 발생했다. 두 격자의 `[40192, 40202)` 진입 집합 `U`는 `|U|=8`(`2^8=256`)로 완전 일치한다.
- `metroflow-q16-causal verify-trace` 양 격자 `prefix_trace.json`·`trace_40500_on.json` 4건 통과. 선행 커밋: `97256b9c58214dfe0a9ded3a892afc2626aeaf87`, diff SHA-256: `a3c805dc9a821df7cc474869a83371227a5bea70b52870e41b856618340dac20`. (인과 최소성 증명은 `C08`에서 수행한다.)

Q16-PARENTS C03@1@f96a3b743b37f56b4fd860c1f17d3209b78566aa18643e78aa8945cea926c691,C04@1@f9590156bc2520afb69cfe2718efb4fd37c287c5ffddddf1f467aa75e2603490,C06@1@609883b81c9aec366f2f1466511928ffe0c95b8555cc0cfbfc945dbd065620c3
Q16-AUDIT 641e00bfeab24d41bb21679a366d0ccae882168ec5f59dd0c7751917e1403223
