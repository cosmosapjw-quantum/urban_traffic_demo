# R01/3 승인 증거 닫힘과 사유·순서 규약

## R10 반증 검토 반영 (B3, M1, M3)
- `reason_schema.tsv`를 `CASES.tsv` 고유 코드 70/70 전체(`(code, stage, field, rc, meaning)`)로 통합했다.
- `mutations.tsv` 의미 검사 순서: `EXPECTATION_EMPTY` / 비정상 종료(`ABNORMAL_TERMINATION`) / 실행 0건(`NO_TEST_EXECUTED`) / `MUTATION_DUPLICATE` **선행** → `MUTATION_MISSING` → `MUTATION_FAILED` → `POSITIVE_CONTROL_FAILED` → `REASON_MISMATCH`.
- 바이트 무결성 vs 의미 실패 분리: 비재봉인 변조(`D01_N01`)는 `gate_hash`/`EVIDENCE_HASH`, 내부 색인을 재봉인한 `FAIL` 행(`D01_N02`, `D01_N03`)은 `gate_semantic`/`MUTATION_FAILED`, 외부 고정 루트 `r_ext` 불일치(`D01_N11`)는 `gate_root`/`EVIDENCE_ROOT`.
- 내·외부 종료값 분리: Q17 검증기 내부 구조화 거부 코드는 `rc=2`(정상은 `rc=0`, 구판 Q16 호환 CLI는 `rc=1` 허용), 외부 메타 감사기는 잘못된 사유나 패닉을 성공으로 집계한 기록을 `REASON_MISMATCH`/`ABNORMAL_TERMINATION`(`rc=2`)으로 거절한다.
- `D08_N09`(`M33` + 3시각 `1800,3600,7200`) 정본화: v1.5.5 `qim-ledger` 실측(`B01`)에서 `stuck_census` 검증이 `RESTART-TIME`보다 먼저 실행되어 `CENSUS_MISSING`을 반환하므로, `D08_N09`는 (a) 라이브 `M33` 2시각 → `CENSUS_MISSING`, (b) 정상 3시각 → `DIGEST_TIMES`, (c) `DIGEST_TIMES` 거절 로그를 `CENSUS_MISSING` 성공으로 인용한 감사 기록 → `REASON_MISMATCH`로 검증한다.
- Lean `Q17.lean` 범위: `r01_hash_closure_does_not_imply_semantic_pass` 및 `r01_reason_mismatch_rejected`(`code, stage, field, rc, sideEffect` 전체 비교)는 이산 부울/구조체 핵심만 증명하며, 파일시스템 DAG 귀납·링크 차단·`r_ext` 결속은 `C01` Rust에서 검증한다.
