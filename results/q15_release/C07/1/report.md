# C07 1 PASS

## 판정

- 질문과 범위: `qim_frame_audit::audit_frames_strict`를 `metroflow-q10-product-integration.rs`의 `--audit-frames`에 연결해 결함 5·6(`frame_sha_must_exist`, `frame_display_totals_must_agree`)을 해결하고, `qim_exec_replay.rs` + `tools/metroflow_exec.py`의 `HTML` 스테이징 봉인·순수 Rust `#native-data` 감사 및 `TRIP-CSV`/`TRIP_CAUSES`/`MOVE_TRACE` 캐시 적중 시 외부 원자적 생성을 구현·검증했다.
- 핵심 결과:
  - `q14_review` 원본 7건 전부 통과: debug 7/7, release 7/7 (기존 제품 결함 6건 전체 해결).
  - `q15_c07_frames_and_outputs` debug/release 각 2/2 (단일 변이 음성 25건 전부 거부, dense/delta/무점유 접기/`--legacy-95` 대조 통과), `q13_frames` debug/release 각 1/1 (`max_atoms`/`nonempty_links` 보완 반영 및 `SUPERSEDED_Q14_SOURCES` 등록), `q14_gate` 10/10, `qim_spatial` 4/4, `q15_c03_restart_ledger` debug/release 각 4/4.
  - `TRIP-CSV`: `closure0` `120 s`(`2643252` B, `reused=true`, `--isolated` 바이트 동일, 미존재 부모 거부) 및 활성 수요 `26400 s`(`offered=3507, exited=1780, completed=1671, post_exit=109, on_road=1663, pending_entry=64, residual=0`; `trip_table`/`trip_causes`/`move_trace` 캐시 적중 새 경로 생성 동일, 기존 경로 덮어쓰기 거부, 체크포인트 조합 사전 거부).
  - `HTML`: `--city` 누락 시 사전 거부, `feeder_2160` `1800 s` 새 실행·적중 동일(`2329083` B, `staging/pending-*` 잔여 0, `VERIFIED` 원자적 게시).
- 다음 준비 노드: `C05`.

Q15-AUDIT 78a671a97e78c4d1437def7d73ca14782c970465e457515d45fecb73a701b94f

## 재현

- 산출물: `results/q15_release/C07/1/frames.json` (`712c510d535bd5120c4b1e6debbf966d291a21fb141930b3a1baa76b18c9379c`), `results/q15_release/C07/1/trip_csv.json` (`19a8e2ac2ba166b00f3d102b4e68f9e0760857548e675b2c2f02c8ec27b77ec7`), `results/q15_release/C07/1/html.json` (`f8dcaae2d029e19fda361850a123ef718854a41396045680c40d09e259e3f52d`), `results/q15_release/C07/1/audit.tsv` (`78a671a97e78c4d1437def7d73ca14782c970465e457515d45fecb73a701b94f`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|C03|1|a62f1c6d9b16f207173228f66f7110a8898ae22ad2e3185c355a602c8ba9bb7b|qim_exec_replay.rs / tools/metroflow_exec.py|
