# C10 1 FAIL

- 선행: `C09 1 PASS` (`C09@1@e854f5bd939d6f5de7f5d9bbaa32ee87eed1bb00637fe57bd6893cd2eb02aada`).
- 순수 Rust 정숙 호스트(`idle >= 0.75`, `guest` 이중 계상 제거) `ABBAAB+6P` 프로파일링 및 `c10-io-bench`는 정상 완료됨(`profile.json` `4e4412de7e9ac1f2a9fcc7bbf641708c48565d2572a8299c539bc2d7d9059f05`, `package_tree.tsv` `82b6f7234de3c21156b09c9c789646e8432d2f769117c7ecc7a98d852f096b5b`, `metroflow-qim-run` `569999c56e95bcd405435b5900fc6e76f372a413f73b9d71b9d3e8ad45312acd`, `python_used=false`).
  - `coarse` (`connected`, 69,120 스텝): `7/7` 채택, 폐기 `0`, 최소 유휴 `0.7566`, `A` 중앙값 `372.440 s`, `B` 중앙값 `359.593 s` (`B/A=0.9655`), `6P` `332.140 s` (`P/A=0.8918`), 최대 RSS `169,095,168 B`.
  - `fine` (`fine-standard`, 138,240 스텝): `7/7` 채택, 폐기 `2`건 보존(`4A#1` `0.7427`, `6P#1` `0.7113`), 최소 유휴 `0.7970`, `A` 중앙값 `413.091 s`, `B` 중앙값 `411.416 s` (`B/A=0.9959`), `6P` `362.074 s` (`P/A=0.8765`), 최대 RSS `178,753,536 B`.
- 실패 원인: 동결 후보 검증 `metroflow q16 --root .`가 `B01/1/A02.json metadata mismatch`(`rc=2`)로 실패함.
- 격리 사본 진단 결과, `C09`가 소유한 `crates/metroflow-control/src/q16_gate.rs`에 결함 3건이 확인됨:
  1. `verify_audit_tsv_and_jsons`가 모든 노드에 `verdict == "PASS"`만 허용해 `B01`~`B03` 기준선 재현 이슈 JSON 9건(`"verdict": "REPRODUCED"`)을 거부.
  2. `check_live_q16_defects`의 `A08` 검사가 `dedup == 0.775`로 잘못 적혀 있음(`0.775`는 중복 계상된 `naive = 155/200`, 정상 `dedup = 155/180 = 0.8611111111111112`).
  3. `check_raw_artifacts`의 `J01` 검사가 `min_sufficient_masks == [32]`만 허용해 `C08/1` 증서 형식(`[{"mask": 32, "items": [5], "inclusion_witnesses": [...]}]`)을 거부.
- 조치: 본 시도를 `FAIL`로 보존하고 최초 원인 노드 `C09`를 `C09/2 REOPEN`으로 재개방한다. `metroflow-rust`는 `metroflow-control`에 의존하지 않으므로 솔버 바이너리(`569999c5...`)는 불변이다.
