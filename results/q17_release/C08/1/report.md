# C08 1 PASS

- 동결 RC 실행기(`metroflow-qim-run=01d60b56a803b8ca3debabc5fa83f8b42d4572846340ef47d10a91daf71a06dc`, `installed.sha256=7048b41e27259198fefbd8dd0e06b6526e6c9b0862635258acdf24d55f12000a`)로 `C07/1`의 두 격자(`coarse 1.25s`, 접두 `40191.25s` / `fine 0.625s`, 접두 `40191.875s`)에서 `2^8=256` 전수 분기(총 512개 Phase A `40500s` 실행)와 `F` 전수(`96×2=192`개 Phase B `86400s` + `108000s` 배출 실행)를 완료했다.
- `coarse` wall: Phase A `1359.633s`, Phase B `3172.724s`, max RSS `1,765,027,840 B` (`1.64 GiB`). `fine` wall: Phase A `756.816s`, Phase B `3525.791s`, max RSS `1,764,638,720 B` (`1.64 GiB`).
- 전수 512개 Phase A 추적 모두 `metroflow-q17-causal verify-trace`를 통과했고, 불법 보류(`min_hold_space_m < required_m`)·만료 보류·미선택 발동은 모두 `0`건이었다. `192/192`개 `F` 분기 전부가 `transit_completed_86400=30020`, `locked_end_86400=0`, `on_road_end_86400=6`, `drain_blocked_108000=0`, `drain_conservation_ok=true`를 달성했다(`|F|=|E|=96`).
- 독립 Rust SOS DP 검증기(`metroflow-q17-causal verify`)와 독립 `minima` 도구가 두 격자 모두에서 완전 일치했다(`grids_agree=true`, `0.3125s` 동률 해소 격자 불필요):
  - `min_breaking = inclusion_minimal_breaking = min_preventing = inclusion_minimal_preventing = [34, 160]` (`34={26702,27132}`, `160={27132,26923}`).
  - `min_sufficient = [32]` (`32={27132}`, `lower_bound_checked_candidates=1`), `inclusion_minimal_sufficient = [32, 130]` (`130={26702,26923}`).
  - `130`의 삭제 증인: 원소 `1(26702)` 제거 → `34(Y=0)`, 원소 `7(26923)` 제거 → `160(Y=0)`.
- **발동 귀속 한계 명시**: 두 격자 모두 `220/256` 분기에서 미발동 기회(`fired_mask != mask`)가 발생했다. 특히 `m=130`에서는 `26923`이 FIFO 셀 `149`에서 `26702` 뒤에 있어 해제 시각(`40205.918s`) 이전에 진입 기회에 도달하지 못해 `fired_mask=2`(`26702`만 발동)였으며, 반면 `m=160`에서는 `27132`와 `26923`이 모두 `40198.84321387069s`(`space=9.592083455756747m`, `uncontested=0`)에 합법 발동해 `fired_mask=160`으로 교착을 예방했다. 따라서 `130`의 생존은 *선택 정책 수준* 포함 극소 충분 원인으로 보고한다.

Q17-PARENTS C07@1@7b7ce1b93cc24d77385e3e1dac6c325cadaed19a2cb4cec6c287cd5a9258d07c
Q17-AUDIT 0bc0d116848ceef1ad3926b5ef3d0739891d07549eb6080a305e01bb2f8deaf9
Q17-FILES 40d4752b5d6ca883b5124357874a11dd778dae29ddbec3d5026e87af09a7a560
