# C01 5 PASS

`V02/1` 결함 수리 반영: `q17_gate.rs`에 `M06`(`artifacts.path`), `M09`(`ISSUES.tsv` 경로 연결성 → `DAG_INVALID`), `M23`(`check_service_tsv_q17`), `M35`/`M36`/이중 격자 `J01` 원자료 재검증(`check_raw_artifacts_q17`, 명시 `6P` `locked_end=0`/`on_road_end=0`), `MINOR 1–4`(전역 패스 순서·`kind ∈ {POS,NEG}`·활성 `V02/mutations.tsv` 125개 키 대조·`verify_installed_manifest` 설치 루트 실파일 해시), `NIT 1–3, 7`(`DAG.tsv`/`ISSUES.tsv`/`PLAN.json`/`PRIOR`/`approval.json` 심볼릭 링크 차단 및 `files.tsv` 행 대조)를 구현했다. `q17_contracts` `89/89`(debug+release), `q17_v02_regressions` `6/6`(debug+release), `q14_gate` `10/10`, `q15_gate` `3/3`, `q16_c09_release_gate` `5/5` 통과. `installed.sha256=3aafd829226c7269b1d6f5270a2ae4dfa96dcedf9f70829dff83f6c533db6b43`, `metroflow-q17-release-gate=765aad175f12...`.

Q17-PARENTS R10@1@1362f459c292e82db394d3d6f407638cbb620ef2b7aa7a961721c8f558ff8a69
Q17-AUDIT c4b8f6a76adb1ac39b6789ebe4f7bf9fc27d7a691980884cc7845f1616648add
Q17-FILES d170af8f507d0bb196ded1f30d7e8d56e65cb64399f0c47a4d888dec2c485bec
