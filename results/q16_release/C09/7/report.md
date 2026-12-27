# C09 7 PASS

- 선행: `C02/1`, `C05/1`, `C06/1`, `C08/1` (`C02@1@cb132a3808ac293041738921b0666be0e2a245bb6320988ad8bcf7709cda9f36,C05@1@4b0118a92566e915050248c66e798785f75c810a22381192c71432fb339642f4,C06@1@609883b81c9aec366f2f1466511928ffe0c95b8555cc0cfbfc945dbd065620c3,C08@1@fc678f4d708523d301ce35b9608871f95eca4e74585fa802694a6dc164199011`).
- `P01/1 FAIL`(PR #46 run `52170368258`) 이후 `C09/6 REOPEN`(`9503528a6226e4ea647279b74ac40a6c8586044a`) 최소 1파일 테스트 수정 반영: `crates/metroflow-control/tests/q16_c09_release_gate.rs` `build_stage` `else` 분기에서 스테이징 `PLAN.json`을 `CANDIDATE_READY`(`release_accepted=false`, `q16_approval_sha256` 제거)로 초기화하고 `repro_minsuff` 덮어쓰기 전 `remove_file` 추가.
- 제품·솔버·프런트엔드 코드 무변경 및 클린룸 정규 stripped RC 재빌드(`git archive 9503528a6226e4ea647279b74ac40a6c8586044a`, `--features python-extension` 기본 피처 포함): `installed.sha256` `5ecec4feb2735959b436854ff255d757a887517fb1c9754f5d15c5a9905ae78a`(`27/27` 바이트 완전 일치) 및 `cli.tar.zst` `e6b6b35ef93089b1e3041834e75a2884e1c143785780ae6c85a43daf62154417` 완전 일치 확인(`_metroflow_rust.so` `7a3b139a...` 포함).
- `C09/5` `rc_inputs.json`, `city_matrix.json`, `integrated.json`(producer=5/verifier=7) 및 `service.tsv`, `policy.tsv`(producer=1/verifier=7) 바이트 동일 결속. 본 시점 이후 모든 코드·테스트 파일은 `P03`까지 동결된다.

Q16-PARENTS C02@1@cb132a3808ac293041738921b0666be0e2a245bb6320988ad8bcf7709cda9f36,C05@1@4b0118a92566e915050248c66e798785f75c810a22381192c71432fb339642f4,C06@1@609883b81c9aec366f2f1466511928ffe0c95b8555cc0cfbfc945dbd065620c3,C08@1@fc678f4d708523d301ce35b9608871f95eca4e74585fa802694a6dc164199011
Q16-AUDIT 6e5fb028651af63fbe18104b98cff6b34dc02ee128fb320dbe6b3e312fba5515
