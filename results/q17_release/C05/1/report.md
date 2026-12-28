# C05 1 PASS

실제 `city120` 검증 중 `temporal.json` 빈 구간이 `digest_times`(`30,90,120`)가 아니라 `series_per_minute`(`60,120`) 기준임을 발견해, `qim_exec_replay.rs`가 `day.json["series_per_minute"]`와 `temporal.json["source_sha256"]`를 HTML 요청 여부와 무관하게 상시 검증하도록 수정했다. `city120` 새 실행·정상 적중(`bins=2`), `d04_empty_temporal`(`TEMPORAL_SCHEMA`), `d04_drop_bin`(`TEMPORAL_COVERAGE`), `d04_dual_swap_zero`(`source_sha256` 불일치 거절; 외부 앵커 전달 시 `OBSERVATION_ANCHOR_MISMATCH`), `M31`(HTML 0개), `A03`, 잘못된 HTML 격리(기존 캐시 보존)와 `d04_*` 8/8·`q16_c05` 2/2 통과를 확인했다.

Q17-PARENTS C04@1@236c45ded7a1f99d04938fbca40eeb481d55d95fe6b927dcfcb9299bc7f1b507
Q17-AUDIT 429ae86aefc77c5c27c989679fe607200b48fa7ac6e5b88b376503035eeb1e37
Q17-FILES 360e0a291936f8a6e08ee00cbe19dbb243c7957d50021a6735c860e8faf7d781
