# C10 3 PASS

- 선행: `C09 5 PASS` (`C09@5@49ec5b6ab8a7e023f72748ad8c95ae8d59508e1c2f9c7b297ac21ba44a1f3d72`).
- 순수 Rust 정숙 호스트(`idle >= 0.75`, `guest` 이중 계상 제거) `ABBAAB+6P` 프로파일링(`profile.json` `b6bc5c97d663dbe8139f2bc33415e8ba45f0f22ea5df43e0523d5970e1fa2811`, `python_used=false`, 독립 `reaggregate` 양 격자 일치):
  - `coarse` (`connected`, 69,120 스텝, 채택 `7/7`, 폐기 `0`, 최소 유휴 `0.7566`): `A` 중앙값 `372.440 s`, `B` 중앙값 `359.593 s` (`B/A=0.9655`), `6P` `332.140 s` (`P/A=0.8918`), `B/P` 최대 RSS `169095168` B (< 4 GiB), `A==B` 비트 일치, `6P` `locked_end=0`, `on_road_end=0`.
  - `fine` (`fine-standard`, 138,240 스텝, 채택 `7/7`, 폐기 `2`건 보존: `4A#1` `0.7427`, `6P#1` `0.7113`, 최소 유휴 `0.7970`): `A` 중앙값 `413.091 s`, `B` 중앙값 `411.416 s` (`B/A=0.9959`), `6P` `362.074 s` (`P/A=0.8765`), `B/P` 최대 RSS `178753536` B (< 4 GiB), `A==B` 비트 일치, `6P` `locked_end=0`, `on_road_end=0`.
- 계산 시간과 캐시 적중 검증 시간을 엄격히 분리(병렬·SIMD 변경 미채택, `v1.5.4` 대비 가속 미주장):
  - `idle_120s`: fresh `16.323 s`, isolated `15.648 s`, hit `0.0283 s`
  - `active_26400s`: fresh `19.373 s`, isolated `19.806 s`, hit `0.0236 s`; `TRIP-CSV` fresh `19.772 s` / hit `0.1648 s` (`30,297`행 일치); `save/resume`(`ckpt=25,200 s`) `33.680 s`
  - `html_two_phase_and_hit`(`1,800 s`, `feeder_2160`): phase1 `23.618 s`, render `0.115 s`, phase2 `0.370 s`, hit `0.1599 s`
- `package_tree.tsv`(`60e3d58fb17ac0950f736e998cfaec7d7e8413b763961229920dec5ba5b0b5b9`): `C09` 설치 목록 27항목 바이트 단위 완전 일치.
- 비순환 후보 봉인: `artifacts/q16_release/candidate.sha256` (`2893a547554e255400f13ac10b98e6870890e314d1e8a5f093d249d0a76738ff`, `199`항목), `docs/qim/PLAN.json` (`c905b59a3a96320a342429ae932461b7bdd594f8048033ccb79ad80e0b1768db`, `CANDIDATE_READY`, `release_accepted=false`).

Q16-PARENTS C09@5@49ec5b6ab8a7e023f72748ad8c95ae8d59508e1c2f9c7b297ac21ba44a1f3d72
Q16-AUDIT c7cdbecc9cc00a1e656d037fa793ced7fc6b86adf44e6b66f8544a7b269c2b75
