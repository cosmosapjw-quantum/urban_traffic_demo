# B02 1 PASS

## 판정

- 질문과 범위: Q14(`v1.5.3`, 게시 증거 `4c43bb29f49776b022ca79205ff4661e2ab09c6a`)의 교착 관측·서비스 행렬·배출·정책 기준선을 입력 및 실행 파일과 결속하고, `trace_plan.rs`로 사건 추적 공백과 `149->113` 저장 길이 조건을 검증한다.
- 관측:
  - **실험 분리 확인**: `C08 feeder_2160`의 `s65_197` 폐쇄는 셀 `3122, 3123`, `[25200, 36000) s`이며 현재 준비된 `feeder_2160.{coarse,fine}.mm.json`은 `schema=qim_multimodal_input_v1`, `bus_detour` 비활성 상태다. `C09 Q09 connected closure0`는 별도 실험(폐쇄 셀 `3116, 3117`, `[25200, 36000) s`)이다.
  - **과거 교착 대조군(`;cycle_guard=off`)**: `40,200 s` 순환 `0`, `40,500 s` 12셀 순환(`[130, 135, 136, 133, 115, 116, 166, 176, 151, 113, 589, 590]`) 및 영향 `213`셀/`2,911`대, `86,400 s` 잠김 `11,102`대·미진입 `16,927`대, 대중교통 `4,813/30,020`(생존자 편향 완료 집단 `P95=14,400.112600 s`, 최대 대기 `60,750.924597 s`), `108,000 s` 배출 후 영구 봉쇄 `28,029`대.
  - **방어 적용(`mixed_closure`)**: 양 격자 모두 잠김 `0`, 미진입 `0`, 대중교통 `30,020/30,020`, `stranded=0`, 도로상 잔여 `6`대, `108,000 s` 배출 영구 봉쇄 `0`. 다만 `P95=17,032.804115 s`(coarse)/`17,023.017332 s`(fine), 최대 대기 `21,347.412932 s`/`21,344.912932 s`로 전용차로 폐쇄(`11,063.587702 s`/`16,540.987324 s`)보다 크게 높다.
  - **사건 추적 공백(`trace_plan.rs`)**: 보고된 4개 창은 `[620544, 636928)`만 덮으며 `[636928, 649350)`의 **`12,422`개 이동 사건이 미수집**이다(최소 추가 4개 창: `636928:4096`, `641024:4096`, `645120:4096`, `649216:134`). 과거 `C05/1`의 `"post_seal_events_in_620544_to_649350": 0` 및 `149->113` 차량 `26923`(`40201.901065110374 s`, seq `621762/621765`)의 최초 원인 서술은 진입 전후 가용 길이 모두 `12 m` 미만(`9.592083456 m -> 4.592083456 m`)이므로 `C05` 전 사건 복원·반사실 검증 전까지 **미확정**이다.
  - **정책 기준선(`closure0`, 28,613 외향 / 8,433 첨두)**: `fixed` `[4688.338, 4725.345] s`, `spillback_enroute_on/off` 모두 `enroute_switches=0`, `dep_sw=13` `[4688.401, 4725.229] s`, `uncontrolled_q08_enroute_on` `dep_sw=10634`, `enroute_switches=30929`, `[5600.820, 5675.561] s`.
- 다음 준비 노드: `R04`.

## 재현

- Q14 증거 커밋: `4c43bb29f49776b022ca79205ff4661e2ab09c6a`
  - `results/q14_release/C05/1/first-transition.json`: `1eecb66ac51686faa52948aba511871a1e43e2daffc3485a4637aec171fd1437`
  - `results/q14_release/C08/2/service.tsv`: `96186a7501a62de42a5c34d4d14d37cf05e21be8c4a9d87865d6c62f228b042a`
  - `results/q14_release/C08/2/drain.json`: `a7e71a256d8467eea58fc09fad2603fbb8d24ced37fdbdf7dc2b910a0469bd74`
  - `results/q14_release/C09/1/policy.json`: `515e89053b9eebc477faa93daa679fafd110e810a7fb44a4be363c5666b113b9`
- 준비 입력 SHA-256: `feeder_2160.coarse.manifest.json` `b21d287fe78002b67452db6aaf293596487c731c1dcafeec176150b4d831276b`, `feeder_2160.coarse.mm.json` `964d25e2eb173670af8becdb8ded9da6c70c05df8eebcdc28cd9089c990217f7`, `closure0.manifest.sparse.json` `844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e`, `closure0.mm.json` `089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff`
- 산출물: `results/q15_release/B02/1/controls.tsv` (SHA-256 `93ef60429a375ff7584a7a2ec5f01a7c4d98d516a11f379d92d5aa0211b68102`)
- 명령: `"$TOOLS/trace_plan"` (`rc=0`) 및 Q14 원자료 집계 추출 (`rc=0`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|B00|1|d341ac4465949f4216c3818bd20689025ec77a0016f14d2d741483aac659fa31|baseline.json 570171ee8575e9cd345d91a5a07f35689a343dd6831129b38f27f9770291bb04|
