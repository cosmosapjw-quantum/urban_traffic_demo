# C05 1 PASS

- `qim_frame_audit.rs`에 비-레거시 1:1 `state_digests`/`frames` 전단사, 전용 행 합산 전 모든 원시 셀(`n + parents.len()`)의 정확한 `u64` 정수·`entered-exited==mass`·프레임 간 단조성 검사, 임의 지평 `audit_spatial_any_horizon`을 구현해 `qim_exec_replay.rs::validate_spatial_summary`에 연결했다.
- `qim_exec_replay.rs`에서 캐시 미스 시 직접 CLI `--render-html`(2단계 미사용)을 실행 전 거부(`entries/` 오염 0), 매 캐시 적중마다 `audit_html_against_receipts` 재검증, 동시 `--html-file` 확정 시 기존 검증본 재사용 및 잔여 스테이징 정리를 구현했다.
- 디버그·릴리스 `q14_review` 7/7, `q15_c07_frames_and_outputs` 2/2, `q16_c05_frames_and_html` 2/2 통과, 실자료 `fabric_compact_river_s11` `120 s` 상태 전이 7/7 및 헤드리스 Chrome 스모크(`5,289,376 B` DOM, 컨트롤 3종) 통과.
- 선행 커밋: `cbb8cb2e93a1884ac665a7fa57664cce7275158d`, diff SHA-256: `169b58c73f49120efc9bfdd6295a7226c0b58191f3608d2ae485a45351a07632`.

Q16-PARENTS C04@1@f9590156bc2520afb69cfe2718efb4fd37c287c5ffddddf1f467aa75e2603490
Q16-AUDIT c2c6801aceb30a378f9a316e6603ff98c48692080adc70faf15e602b4ae210d5
