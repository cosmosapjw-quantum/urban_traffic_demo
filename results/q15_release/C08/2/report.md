# C08 2 PASS

- 선행: `C04 2 PASS`(`5f4d111dfcb4ade72e3b567c3873b5da55db2ae07e1097ad4b2b2b24c9a6de87`), `C06 2 PASS`(`d9c25e94f44d464ef97983baf88158a81817d6bfbf9207df21ece588026b5ae3`), `C07 2 PASS`(`1bd69854bff7c3e8abe7c769046367ebdc5819a51bed641d57fb04db061de307`).
- 재인증: 수정된 `q10_tdsp.rs` 하에서 `q15_c08_cert`를 10개 `closure0` 암 전체(`286,130`개 경로, `RAYON_NUM_THREADS=12`, 결정적 실행)에 새로 실행했고 `C08/1/policy.json`과 전 암 후회비용 구간·계수 완전 일치를 확인했다. 재빌드 `metroflow`로 `120 s` 3개 정책 캐시 키 분리(`fixed`/`spillback_on`/`candidate_on` 모두 상이)도 재확인했다.
- 산출물: `policy.json`(`8bfe54c75fd43a92541d28fdb1acf9f5de9156686163d2c86e75e728c0c988d2`), `switches.tsv`(`1224e2d2d3b0adedf483d0e68030805f47dd372d1e7631543aad6fb54d1970d8`).
- 정확한 수치(및 `C08/1/report.md` 문구 오기 3건 정정; 원시 `C08/1/policy.json`은 무결, 푸시 이력은 무변경 유지):
  - `fixed`: `out=[4688.338, 4725.345]`, `pk=[7217.965, 7291.340]`, `maxw=32743.292 s`
  - `uncontrolled_q08_enroute_on`: `out=[5600.820, 5675.561]` (`PROVEN_REGRESSION`)
  - `candidate_upstream_off`: `out=[4588.349, 4626.395]`, `pk=[7070.628, 7146.610]`
  - `candidate_upstream_on`: `out=[3345.160, 3407.809]` (`off` 대비 엄격 여유 `+1180.540 s`, `fixed` 대비 `+1280.530 s`; *C08/1 보고서의 +1455.403 s는 `peak_exposed` 엄격 여유였음*), `pk=[5514.460, 5615.225]` (`off` 대비 `+1455.403 s`), 도로 실측 평균 `5649.084 s`, `p90=10583.638 s`, `p95=11400.249 s` (*C08/1 보고서의 10583.638 s는 p90였음*).
  - `candidate_upstream_nodep_on`: `out=[3331.362, 3392.346]` (`fixed` 대비 엄격 여유 `+1295.992 s`; *C08/1 보고서의 +1620.818 s는 `peak_exposed` 엄격 여유였음*), `pk=[5498.806, 5597.147]` (`fixed` 대비 `+1620.818 s`).
- 승격 판정: `candidate_promoted_to_default=False` (`KEEP_OPT_IN_NOT_PROMOTED` — `maxw` 악화 및 `cycle_guard` 보류 급증으로 기본값 승격 차단 유지). `c06_default_feeder_2160_regression_check.exact_match=True`.
