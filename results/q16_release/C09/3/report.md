# C09 3 PASS

- 선행: `C02/1`, `C05/1`, `C06/1`, `C08/1` (`C02@1@cb132a3808ac293041738921b0666be0e2a245bb6320988ad8bcf7709cda9f36,C05@1@4b0118a92566e915050248c66e798785f75c810a22381192c71432fb339642f4,C06@1@609883b81c9aec366f2f1466511928ffe0c95b8555cc0cfbfc945dbd065620c3,C08@1@fc678f4d708523d301ce35b9608871f95eca4e74585fa802694a6dc164199011`).
- `C09/2 REOPEN` 수정 완료(`crates/metroflow-control/src/q16_gate.rs`, `crates/metroflow-control/tests/q16_c09_release_gate.rs`, TDD RED→GREEN debug/release 각 `5/5 PASS`):
  1. `B01`~`B03` 비-`NODE` 기준선 이슈 JSON의 `"verdict": "REPRODUCED"` 허용(`NODE.json` 및 `C01`~`P03`는 `"PASS"` 강제 유지).
  2. `check_live_q16_defects` `A08` 게스트 중복 계상 제거 검증식 정정(`dedup == 155.0 / 180.0`, `naive == 0.775`).
  3. `check_raw_artifacts` `J01` `min_sufficient_masks` 객체 배열 형식(`len == 1 && a[0]["mask"] == 32`) 지원.
- 정규 stripped RC 재빌드(POSIX `tmpfs` 패키징, `27`항목, `installed.sha256` `f4794cf0e591348eadb44aee0b6437f8980722cfa48ea84f97ddd9d0b87e9e08`):
  - `metroflow-rust` 4종 바이트 불변 확인(`metroflow-qim-run` `569999c5...`, `metroflow-morph-city` `4fb3e74e...`, `metroflow-qim-luti-step` `d7bf4c2e...`, `_metroflow_rust.so` `7a3b139a...`).
  - `product-integration` 재실행(10개 솔버 씰 재사용 + 신규 `bin/metroflow` `15e02e08...` 공간/재생/프런트엔드 감사 통과) 및 Campaign 6 `live_replay` 전건 재실행 통과(`c120`, `c26400`, `TRIP-CSV`, `HTML` 2단계·적중·거부 `rc=2`).
  - `service.tsv`(`c96587233ef81ed3e14ad8c1f12ef988bc889cc69ce9bb6497b66c47a0a158db`, producer=1/verifier=3) 및 `policy.tsv`(`2c97072d597839d4e55ab437470b073621f3d33d1cc5bfcd9638d639743050bc`, producer=1/verifier=3)는 동일 솔버 `569999c5...` 출력을 그대로 검증 결속하고, `rc_inputs.json`(`4dcf57e91b73a1c2d5079ea65d2112232a57c34f87737ccc5a8b903aa2e279c2`), `city_matrix.json`(`183ba814bc845cce023778042b41d64270266d78ec3b4999a12086919c309d7d`), `integrated.json`(`fabcbc89beeddb5a7b17e5d1aebe34fe0b6e5a2783d96ab84d6a777ffcde3a48`)은 Attempt 3에서 재산출함.
- `audit.tsv`(`79362c1cb12c2e6f5036629f01ec0933d19ac0dd77dcf903d875412146267437`), 본 커밋 이후 제품 코드는 `P03`까지 동결된다.

Q16-PARENTS C02@1@cb132a3808ac293041738921b0666be0e2a245bb6320988ad8bcf7709cda9f36,C05@1@4b0118a92566e915050248c66e798785f75c810a22381192c71432fb339642f4,C06@1@609883b81c9aec366f2f1466511928ffe0c95b8555cc0cfbfc945dbd065620c3,C08@1@fc678f4d708523d301ce35b9608871f95eca4e74585fa802694a6dc164199011
Q16-AUDIT 79362c1cb12c2e6f5036629f01ec0933d19ac0dd77dcf903d875412146267437
