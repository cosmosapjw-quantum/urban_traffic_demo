# C09 2 PASS

- 선행: `C08 2 PASS`(`589f4ab4619ab4c07ce3a9a7d83a68dc922f6a5dd22df7e790fe6f75f26b6432`).
- 통합 드라이버 재실행: 수정된 `q10_tdsp.rs` 하에서 4개 C09 드라이버(`policy-eval`, `city-traffic`, `morphology`, `product-integration`)를 재빌드·실행해 `71`개 `metroflow.driver_seal.v1` 봉인 재사용 검증과 `q15_c09_reuse_falsify` `1/1` 통과를 확인했다. `metroflow-qim-run` 바이너리 SHA-256은 `c8696ba0d86bcf49db0bee471100b0d4851f403de5e7dab391845461d2000c0a`로 무변경이다.
- 산출물 해시: `policy.json`(`11629bc0957f0664d90cd9a406cb8d26f4fa6b66795e9308bf5b53231934a4f3`), `matrix.json`(`d1fa563a01a13d55ad8c28c1fdd871c6c7f2eecc5440f8f33bf0be857493d07f`), `loto.json`(`a395925c1c225d2214133fb098813d70f56ab927e520d630205bed80654407f9`), `combined.json`(`23dff1c1c039c715bb34ef280d8d8f7fd36f88890ff595ebad004abdf50c4881`), `live_audit.json`(`23f0a7ec4fc01c1acbba71717c4bd5d328b46921c5334324380e841c10606620`), `audit.tsv`(`d3bf796f3a85d5791fd1435f19f17a00962cb3ee5c6b7a9d6f1260c8afcb2ea7`).
- 필수 추가 감사 6항목(`live_audit.json`, `idle_120s` + 활성 `active_26400s` `offered=3507, completed=1671, on_road=1663, pending=64, residual=0` + `feeder_2160` `1800 s` HTML):
  - `CACHE-SUM`: `120 s`·`26,400 s` 모두 요약 `999` 변조 거부(`rc=2`/`2`).
  - `CACHE-SET`: `120 s`·`26,400 s` 모두 `day.json` 및 목록 행 동시 삭제 거부(`rc=2`/`2`).
  - `RESTART-TIME`: `120 s`(`30,90,120`·`30,60,90,120`, `ckpt=60`)·`26,400 s`(`10000,26400`·`10000,25200,26400`, `ckpt=25200`) 직접 실행과 완전 일치.
  - `TRIP-CSV`: 캐시 적중 시 새 경로 `TRIP_TABLE`·`TRIP_CAUSES`·`MOVE_TRACE` 생성 및 바이트 일치(`26,400 s` `trip_csv_bytes=2946595`).
  - `HTML`: `--city` 누락 거부(`rc=2`), `feeder_2160` `1800 s` 새 실행·적중 `view.html` 동일(`311b89c0bc3c34d5f930536a5c9b9dab3e7e53a4b141daa7aedbff0bbb2da600`).
  - `RUST-LEDGER`: `metroflow qim-ledger` 단독 결과와 프런트엔드 요약 일치, `on_road+1` 잔차 변조 거부.
- `default_vs_explicit_120s`: 기본 사양과 명시적 사양 캐시 키 분리 확인(`8398c51dbdc1` != `0ffdde6a1d9f`).
- `ZIP-LINK`는 `C10/2` 및 `V01/2`에서 검증한다.

Q15-AUDIT d3bf796f3a85d5791fd1435f19f17a00962cb3ee5c6b7a9d6f1260c8afcb2ea7
