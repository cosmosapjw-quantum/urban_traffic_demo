# V03 1 PASS

- 선행: `C10 2 PASS`(`d52e2fd15036b2e64419f7874484579ad95c77bab98d4a0a84719588b8824bee`), `V01 2 PASS`(`2111a9fad6ac4b0578a91b16611d628c749aceb06d87bafa8bd86a2cb46de481`), `V02 1 PASS`(`efa0eed62e9c3459f0d5c3e74d014c22ca594b195219a3721d0e81150f6a4d01`).
- 승인 파일: `artifacts/q15_release/approval.json`(`d44d567aea507e7671b8d81284150f838c4860ff6ca643bb39f33fc91f22f516`), 대상 후보 `candidate.sha256`(`8d3dd5670300a0dc3a7186769be6a6e17f173c3d90d421cbf004b8f10e2704d5`), `docs/qim/PLAN.json`(`APPROVED`, `release_accepted=true`).
- 릴리스 노트·정본: `docs/qim/RELEASE_NOTES_v1.5.4_KO.md`(`33c5effc6393011cadaa52b01b88014e68a6705b6f332b748644941d5095102b`), `docs/qim/RESEARCH_SSOT_KO.md`(`0121563ebfe2f22544119e569e7873e4505d34f2a511ff979d012979bf4f97ea`).
- 격리 `v1.5.3` 롤백 리허설(`aa040e1f1f1e`): `PLAN.json` `version=1.5.3` 및 `metroflow-q14-release-gate --require-approved` 통과.
- `V03` 변조 거부 확인(`v03_audit.json` `0d14c9336229c0b6a743f3bacbe429047248216b11c335f258f945e65195e385`): `V03` 행 삭제, `V03/1/audit.tsv` 행 삭제, 구 `V02` 해시 변조, `approval.json` 변조, 후보 자기 참조 삽입 전건 `--require-approved` 거부.
- 7개 추가 감사 항목(`CACHE-SET`, `CACHE-SUM`, `HTML`, `RESTART-TIME`, `RUST-LEDGER`, `TRIP-CSV`, `ZIP-LINK`) 승인 결속 확인(`audit.tsv` `a74d4482f706fa03d69e4c1c33a09110e3ab6220d297c816a43a21d308987573`).

Q15-AUDIT a74d4482f706fa03d69e4c1c33a09110e3ab6220d297c816a43a21d308987573
