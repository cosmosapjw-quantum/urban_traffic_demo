# P03 1 PASS

- 선행: `P02 1 PASS` (`P02@1@c4183674631b32a74cf87e869258f29e29c250677e90f577c1beb2ea5c756ba1`).
- 비인증 공개 HTTPS 재설치(`reinstall.json`, `6b709ed2b780f12be9473e3986c05791d42820f7cfed5e5f0720737d1e284af5`): `v1.5.5` 자산 6종(`SHA256SUMS` `b3a7752827acfb539ec04570e00ad73b24317504062c32721c28de554c01db49`) 및 `v1.5.5.tar.gz`(`38b55184c686d401f3166e7617f6f12d49d057184ff3b4f9c816180f634fefd7`)만 내려받아 빈 `HOME`·`--no-cache-dir`로 설치 완료(`27/27`, `-IB`/`-sB`).
- 재설치 실행기 기능·성능·화면 검증: `diamond9` `7,200 s` 4조합(CSV `8c3c5357...`/`c9499952...`), `Q09` `120 s`·`26,400 s`(`3507=1671+109+1663+64`, 잔차 `0`, `25,200 s` 재시작 일치, `TRIP-CSV` `30,297`행 `f3852f1f...`), 2단계 `HTML`+적중, Headless Chrome CDP 4뷰포트 `24/24 PASS`.
- 부정 반례(`rc=2` 및 정확한 오류 문자열 확인): `A01` 변조 `mm` 거부(`multimodal input identity or schema differs`), `A03` `--city` 누락·단일 호출 `--render-html` 거부, `A05` 중복 키 JSON 거부, `A07` `c120` `completed=999 > exited 0`·`c26400` `completed=9999 > exited 1291`·`stuck_census` 누락 거부, `A08` `PATH=/nonexistent` selftest(`dedup=155/180`, `python_used=false`), `q15` 거부(`rc=2`), `v1.5.4` 승인 오용 거부.
- 정직 공시(`V02` `M32`/`M33`): `V02/1`·`V02/2`의 `M32`/`M33`은 빈 `expected_substr`로 3-digest 캐시 항목(`[10000,25200,26400]`)에 `--digest-times 10000,26400`을 전달해 `RESTART-TIME mismatch`로 거부되었다. 본 `P03/1` 및 `q16_c03_vehicle_ledger.rs`에서 정확한 `completed>exited`·`missing stuck_census` 오류 문자열을 직접 검증했다. 향후 `v1.5.6` 과제로 `completed < exited`일 때 종단 trip 기록과의 교차 검사를 기록한다.
- 태그 트리 검증 및 소스 전용 시험: `plan validate`, `q16 --require-approved`, `metroflow-q16-release-gate --require-approved`, `J01` 양 격자 `metroflow-q16-causal verify`, 소스 전용 `cargo test` `26` 통과 / `0` 실패.
- 사전 복원 리허설(`restore.json`, `d12e1547e09679c372c95a263c0495dd7cf4c0ebe32741ab8f5437e64b10e431`, `P02_1_COMMIT` 기준): Git bundle(`3324cde1d0716225361e5d9bd33c8939b1693071251fa284feb1bf78aa11c63a`, `fsck --full`·태그 일치·gate OK) 및 POSIX `ZIP-LINK`(`93768816e7e33383bada08ef24ca654b4b866d599c063c5ce3d52a36774e82d4`, `14445`항목=`14337` reg + `102` exec + `6` symlink, 오차 `0`). 최종 `P03` 포함 아카이브 독립 복원 검증은 외부 `FINAL_ACK.json`에 기록된다.

Q16-PARENTS P02@1@c4183674631b32a74cf87e869258f29e29c250677e90f577c1beb2ea5c756ba1
Q16-AUDIT 5a5554096efc3706cdda68f4cbb29efe77e35b2310e0e7c867231c7ef7bf3043
