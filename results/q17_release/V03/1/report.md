# V03 1 PASS

후보 `candidate.sha256`(`4aa5ed095ef425254ffe8810b5d2cf3c0571508ad2ae3af0421ddf75ac8dede2`, `302`항목)와 활성 시도 `C10/5`(`e2577737...`), `V01/4`(`1a7ae86e...`), `V02/2`(`b3002f94...`), 설치 매니페스트 `installed.sha256`(`3aafd829...`, `30`항목)를 `artifacts/q17_release/approval.json` 및 `docs/qim/PLAN.json`(`APPROVED`, `release_accepted=true`)에 결속했다.

- `v1.5.5`(`c5c0d057...`) 격리 복귀 리허설 통과: `metroflow-q16-release-gate --require-approved` 성공, `diamond9` `10=10` (`residual=0`) 및 `v1.5.5` vs `v1.5.6` 최종 상태 해시 일치(`dd1975f15b11146f820b6f6383d3b25b916e73aab0bd1d08d7b156bdb2b3a73d`).
- 오염 사본 5종(`reused_v155_approval`, `deleted_v03_row`, `wrong_v02_attempt`, `bad_evidence_root_sha256`, `bad_installed_manifest_sha256`) 전부 `rc=2` 거부.
- `RELEASE_NOTES_v1.5.6_KO.md` 및 `RESEARCH_SSOT_KO.md`에 `m=130`(`table_only`, `fired_mask=2`), 비승격 opt-in 기능, 비차단 잔여 `MINOR` 및 Q16 `MINOR` 7건 현황을 정직 공시했다.

Q17-PARENTS V02@2@b3002f949956d522ceb018ded0565328791665d7ea945b098ec27c4e6d3ce01a
Q17-AUDIT 20fd7f308d715cfd11dc5e626fb36a409a3ded76b8b00a913a3ff34e9a0812cb
Q17-FILES 609dd242ecfd8a9b6d2afa7d2b59e20041ad0e8cbb29f8d1e1fade30f8a15a08
