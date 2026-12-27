# C10 2 PASS

- 선행: `C09 3 PASS` (`C09@3@9fe924782dd8a0e45b881d0413f2c9a2defccf1283a28c3d9d75e9df0fc862a4`).
- 순수 Rust 정숙 호스트(`idle >= 0.75`, `guest` 이중 계상 제거) `ABBAAB+6P` 프로파일링(`profile.json` `e03631e506cf101dac7800f0d163b7067b5caae8e7395919a4ad67c318f103fe`, `python_used=false`, 독립 `reaggregate` 양 격자 일치):
  - `coarse` (`connected`, 69,120 스텝, 채택 `7/7`, 폐기 `0`, 최소 유휴 `0.7566`): `A` 중앙값 `372.440 s`, `B` 중앙값 `359.593 s` (`B/A=0.9655`), `6P` `332.140 s` (`P/A=0.8918`), `B/P` 최대 RSS `169095168` B (< 4 GiB), `A==B` 비트 일치, `6P` `locked_end=0`, `on_road_end=0`.
  - `fine` (`fine-standard`, 138,240 스텝, 채택 `7/7`, 폐기 `2`건 보존: `4A#1` `0.7427`, `6P#1` `0.7113`, 최소 유휴 `0.7970`): `A` 중앙값 `413.091 s`, `B` 중앙값 `411.416 s` (`B/A=0.9959`), `6P` `362.074 s` (`P/A=0.8765`), `B/P` 최대 RSS `178753536` B (< 4 GiB), `A==B` 비트 일치, `6P` `locked_end=0`, `on_road_end=0`.
- 계산 시간과 캐시 적중 검증 시간을 엄격히 분리(병렬·SIMD 변경 미채택, `v1.5.4` 대비 가속 미주장):
  - `idle_120s`: fresh `18.908 s`, isolated `18.409 s`, hit `0.0366 s`
  - `active_26400s`: fresh `22.892 s`, isolated `23.072 s`, hit `0.0271 s`; `TRIP-CSV` fresh `19.167 s` / hit `0.1746 s` (`30,297`행 일치); `save/resume`(`ckpt=25,200 s`) `32.804 s`
  - `html_two_phase_and_hit`(`1,800 s`, `feeder_2160`): phase1 `20.153 s`, render `0.095 s`, phase2 `0.293 s`, hit `0.1196 s`
- `package_tree.tsv`(`d601058698bda32568214ec00259de8ea2f527b47fa35278f9809fa1bc718b51`): `C09` 설치 목록 27항목 바이트 단위 완전 일치.
- 비순환 후보 봉인: `artifacts/q16_release/candidate.sha256` (`b0cf10a541e6c5ba87b50e057042a49eef5f1d5eb1baeec0681920124365f59a`, `199`항목), `docs/qim/PLAN.json` (`9ac59921a648ad0bbc7e8942f9e8e076bebd6d0947b9436d31d556fb3958bdb6`, `CANDIDATE_READY`, `release_accepted=false`).

Q16-PARENTS C09@3@9fe924782dd8a0e45b881d0413f2c9a2defccf1283a28c3d9d75e9df0fc862a4
Q16-AUDIT 833b43d562c148ce369adabe371a8ae2a29d8027753a0fd6297b5aaba21609c8
