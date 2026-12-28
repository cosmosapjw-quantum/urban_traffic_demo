# P03 1 PASS

비인증 공개 원격 URL에서만 `v1.5.6` 릴리스 자산 6종과 `v1.5.6.tar.gz`(`b7fba577c6346eaf...`)를 내려받아 빈 `HOME`/무캐시 새 venv 클린룸에 재설치하고 11/11 검증 항목을 모두 통과했다.

- `SHA256SUMS` 5/5 OK, `installed.sha256` `30/30` OK (`3aafd829...`), `diamond9` `off`/`on` (`10=10`, `residual=0`).
- `Q09 120 s`(60 s 재개 일치) 및 활성 `26,400 s`(`30,297`행 `TRIP-CSV` `5508d786...` 새 실행/적중 일치, `25,200 s` 재개 일치, `3,507 = 1,671 + 109 + 1,663 + 64`, `residual=0`).
- `city120` 2단계 HTML 게시/적중, `example` 단독·통합 HTML(`4,425,163 B`), 헤드리스 Chrome 4뷰포트 `12/12 PASS`(오버플로/콘솔오류 0).
- 설치본 음성 대조(`rc=2`): `M31`(`HTML_PENDING_REQUIRED`), `M32`(`COMPLETED_GT_EXITED`), `M33`(`CENSUS_MISSING`), `D05_N01`(`ENTERED_NEGATIVE`), `D04_N03`(`TEMPORAL_SCHEMA`), `q16`(`rc=2`), `v1.5.5` 승인 오용(`CANDIDATE_MISMATCH`).
- 공개 `v1.5.6.tar.gz` 대상 `plan validate-repo`, `q17`/`release-gate`(`APPROVED`, `302`항목), `metroflow-q17-causal verify`(coarse/fine), 소스 전용 release 회귀 시험 `105/105`(`q17_contracts=89`, `q17_v02_regressions=6`, `q17_c07_lawful_hold=3`, `q14_review=7`), `v1.5.5` 복귀 게이트(`APPROVED`, `199`항목) 통과.
- POST SHA 포함 최종 Git bundle·POSIX `latest.zip` 복원 및 외부 `FINAL_ACK.json`은 본 커밋 push 직후 완료한다.

Q17-PARENTS P02@1@ad6338a669895a64e048f69cc7ad203f80debff55d28d159f2ae06ba544c0c08
Q17-AUDIT 59b6e181db98d921d1e980d07d9ba862115d80e718f477a75481b26564bc00e0
Q17-FILES 796088c3936599463b69a708706849a04579b7ee46d2a112297607e3465b9e9d
