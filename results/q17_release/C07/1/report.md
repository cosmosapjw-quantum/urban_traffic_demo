# C07 1 PASS

- `v1_q16_causal.rs`, `v1_qim_road.rs`, `v1_qim_engine.rs`에 `HoldMode::{LawfulQ17, LegacyQ16PreCand}`를 구현하고, `LawfulQ17`에서 읽기 전용 승자 판정 후 예약/점유 갱신 직전에만 합법 보류를 집행하도록 강제했다(`q16_gate.rs`/`q17_gate.rs` 갱신 및 `tests/q17_c07_lawful_hold.rs` 3건 추가).
- 단위·통합·회귀 시험(debug+release): `q17_lawful_hold` 4/4, `q17_c07_lawful_hold` 3/3, `q17_contracts` 89/89, `q14_review` 7/7, `q15_gate` 3/3, `q16_c01..c09` 22/22 전부 PASS.
- 30개 항목 stripped RC 설치본을 동결했다(`installed.sha256=7048b41e27259198fefbd8dd0e06b6526e6c9b0862635258acdf24d55f12000a`, `metroflow-qim-run=01d60b56a803b8ca3debabc5fa83f8b42d4572846340ef47d10a91daf71a06dc`). 이후 `C08`–`C10`, `V01`, `P02`는 결함이 없는 한 동일 바이너리 해시를 공유한다.
- 이중 격자(`coarse 1.25s`, 접두 `40191.25s` / `fine 0.625s`, 접두 `40191.875s`) 모두 관찰기 ON/OFF, 재개, `m0` `lawful_q17`의 `40500s` 상태 해시가 비트 단위로 일치했다(`coarse`: `63468af2...`, `fine`: `55556476...`). 첫 `P_B` 전환(`40199.773282028014s`, `road_move`, phase 1)과 첫 `P_H0` 전환(`40201.901065110374s`, `hole_mature`, phase 0), 8개 진입 결정 집합 `U`(`|U|=8`)가 두 격자에서 동일했다.
- `mask=34 ({26702, 27132})` 쌍별 대조: `legacy_q16_precand`는 `26702`를 여유 공간 `4.592083455756747m < 5.0m` 시점(`coarse 40191.25s`, `fine 40191.875s`, `fine_diag 40191.25s`)에 조기·무경합 보류(`uncontested=390/416/426`)하여 접두 의존성 및 `coarse`/`fine` 통과 순서 역전을 일으켰다. 반면 `lawful_q17`은 `40194.94055087716s`(`space=9.592083455756747m >= 5.0m`, 전 구간 `min=7.592083455756747m >= 5.0m`, `uncontested=0`)에서만 경합 승자로 보류했으며, `fine`의 두 접두(`40191.25s` vs `40191.875s`)에서 동일한 `40500s` 해시(`0d8a6691...`)와 일관된 통과 순서를 보였다(`26702`: `40205.91841669115s`, `27132`: `40358.015834708865s`).

Q17-PARENTS C02@1@f45de8c0d01f65a3fd599383dcf17e13bd963ca038b223d1702bf367d6eb25ea,C03@1@14f93ddbe64e48cca66259f3e6cc6856560821055f9103dedbaf6d4ea6fa4556,C04@1@236c45ded7a1f99d04938fbca40eeb481d55d95fe6b927dcfcb9299bc7f1b507,C06@1@ee961dc31be99dce3528f853ae590c9abbc693fc22c0f006e77442de7d2a9936
Q17-AUDIT 7b871e674d66fbed1496bc53a52c5941ee0ae911f4788eea93a2ed174b7f5ff2
Q17-FILES 980fc9e2d8f41a5d988533f069c58e0389d9f77cfa2b958d9f018ee7b822e58a
