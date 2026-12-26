# C09 1 PASS

- 선행 노드와 의존성: `C08 1 PASS`(`35e35afb20338bc4c5183bab55a20025649a9a7cf219991284ce18f4e674e595`). 변경 시 `C10`, `V01`–`V03`, `P01`–`P03` 영향.
- 드라이버 재사용 강화: `crates/metroflow-control/src/qim_exec_replay.rs`에 `write_driver_seal`/`verify_driver_seal`(`metroflow.driver_seal.v1`: 실행 파일·입력·정규 사양·스레드·지평·관측 시각·출력 파일 SHA-256 + 2단계 검사된 `u128` 보존 원장)을 추가해 5개 드라이버(`metroflow-q14-service-matrix.rs`, `metroflow-q10-policy-eval.rs`, `metroflow-q10-morphology.rs`, `metroflow-q10-product-integration.rs`, `metroflow-q10-city-traffic.rs`)에 적용하고 `q14_gate::SUPERSEDED_Q14_SOURCES`에 등록했다. `morphology.rs`의 과거 Q10 고정 SHA 3개와 `city-traffic.rs`의 구형 재사용 헬퍼를 제거했으며, 3도시 원 계약은 `prlimit --as=8589934592` 하에서 도시별 3회 독립 새 프로세스로 실행했다.
- 산출물 해시: `policy.json`(`edceb294cb8d832b83c9f98d252356d7fcd264801e39d6ffaab8ff408fe9f3df`), `matrix.json`(`3a4dc6cb40091bd18b546c1c099dcd676f2cc065ee424480485cfd4638e3694a`), `loto.json`(`9a4ddc10154ef1d0008f89a462020ba41e3c4aaeeb634d167a7de0e37f9d3db6`), `combined.json`(`78ddc707900f129174693e37dd2b4f6e03e1d15c7281e6c1399fb05ddc4e942f`), `live_audit.json`(`ea52d3d54dcd6d87108af60a51aec8771c647499cc6fe36c3ee31efc33051d17`), `audit.tsv`(`0a8be578b1a741d07367d3ce5711aa68a5a50e6e6154ff981e2c0c2255b2d6b8`). 실행 작업 트리에 총 `71`개 `driver_seal.json` 봉인 확인.
- 반증·회귀 시험: `q15_c09_reuse_falsify` `1/1`, `q13_gate` `2/2`, `q14_gate` `10/10`, `q15_c03_restart_ledger` `4/4`, `q15_c07_frames_and_outputs` `2/2`, `metroflow qim-ledger` 실 `resume.json`(`63884==63884`, `residual=0`).
- 전체 통합 실행 결과(`VERIFIED`):
  - **정책(`policy.json`)**: `causal_enroute_witness` `switches=4`, 신규 `closure0` 5암 전원 `locked_end=0`/`on_road=0` — `fixed` `[4688.338, 4725.345]`, `spillback_enroute_off/on` `[4688.401, 4725.229]`(`dep=13, enr=0`), `uncontrolled_q08_enroute_on` `[5600.820, 5675.561]`(`dep=10634, enr=30929`, `off` 대비 외향·첨두 모두 `PROVEN_REGRESSION`).
  - **도시·교통(`matrix.json`)**: 3도시 원 계약(`step_s=5`, `86,400 s`, `prlimit --as=8589934592`, 3회 독립 새 프로세스 및 `28,800 s` 재시작 비트 일치, CFL `dt=5` 일치): `river_weekday_s17` `wall=150.1s`/`rss=3190MiB`, `coastal_weekend_s41` `wall=83.7s`/`rss=1583MiB`, `valley_weekday_s7` `wall=90.7s`/`rss=611MiB`. `CFL 15/15` `gate_pass=true`, 경로 3격자 `gate_pass=true`, `2×5` 서비스 `gate_pass=true`(`dedicated`/`mixed` `43,200 s` 재시작 비트 일치, `mixed_closure` `coarse` `30,020/30,020` `d39ace7f6ea80fd2...`, `legacy_off_negative_control_locked=true`).
  - **형태·LOTO(`loto.json`)**: `sweep_50_prod=true`, `loto_109x2_town_clustered=true`, `leakage_injection_audit.strict_sensitivity_detected=true`, `flagship_24h_prod_city=true`.
  - **제품 통합(`combined.json`)**: `gate_pass=true`, `TransitRowMode::Off` `C04` 비트 일치, `combined_dyadic_causal_dedicated` `1t==8t`(`968.9s` vs `564.7s`, `transit=30,020/30,020`), `43,200 s` 재시작 비트 일치, 두 96프레임 HTML 화면(`default_product` `html_sha=8a318fe3007d28ba...`, `combined_dyadic_causal_dedicated` `html_sha=7c0389b076d0fead...`) 모두 `frames_observed=96`, `unobserved_digest_times_s=[]`, `audit_language="rust"`, `raw_ledger_mismatches=0`, `out_of_bounds_or_truncated=0`(`1280x720`, `1920x1080`, `2560x1440`), River `LUTI=APPLIED`, 후속 `3,600 s` 보존 잔차 `0`.
- 필수 추가 감사 6항목(`live_audit.json`, `120 s` 무투입 및 활성 `26,400 s` 구간 `offered=3507, exited=1780, completed=1671, post_exit=109, on_road=1663, pending=64, residual=0` + `feeder_2160` `1800 s` HTML):
  - `CACHE-SUM`: `120 s`·`26,400 s` 모두 요약 `999` 변조 거부(`rc=2`).
  - `CACHE-SET`: `120 s`·`26,400 s` 모두 `day.json` 및 목록 행 동시 삭제 거부(`rc=2`).
  - `RESTART-TIME`: `120 s`(`30,90,120` 및 경계 `30,60,90,120`, `ckpt=60`) 및 `26,400 s`(`10000,26400`, `ckpt=25200`) 직접 실행과 완전 일치.
  - `TRIP-CSV`: 무출력 캐시 적중 시 새 경로 `TRIP_TABLE`(`120 s` `2,643,252 B`, `26,400 s` `2,946,595 B`), `TRIP_CAUSES`, `MOVE_TRACE` 원자적 생성 및 새 실행 해시 일치.
  - `HTML`: `--city` 누락 사전 거부(`rc=2`), 정상 `feeder_2160` `1800 s` 새 실행·적중 동일(`view.html` `2,329,084 B`, `98e72c79d3a9ab60...`), staging 정리 완료.
  - `RUST-LEDGER`: `metroflow qim-ledger` CLI 단독 결과와 프런트엔드 요약 일치, `on_road+1` 잔차 변조 거부.
- 기본값 대 명시적 사양(`default_vs_explicit_120s`): `kinematic-wave` 기본값과 명시적 `admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors`가 서로 다른 캐시 키로 엄격히 분리됨을 확인했다.
- 한계: `C09` 드라이버 내부 JSON의 일부 `schema`/`upstream_receipts` 필드는 Q14 호환 드라이버 명칭을 유지하며, 실제 Q15 선행 결속은 본 보고서와 `events.tsv`/`q15_gate.rs`에서 수행한다. `ZIP-LINK`는 `C10`에서 처리한다.

Q15-AUDIT 0a8be578b1a741d07367d3ce5711aa68a5a50e6e6154ff981e2c0c2255b2d6b8
