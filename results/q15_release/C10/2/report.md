# C10 2 PASS

- 선행: `C09 2 PASS`(`2fe261bb529837cd152d287257ff67c86a631f13ac04399a86963e8fddd9d928`).
- `q15_gate.rs` 보강 및 동적 활성 시도 결속: `REQUIRED_IN_CANDIDATE`를 정적 14개 + `required_attempt_files(&active_pass)` 동적 검증(비활성 구시도 혼입 차단 포함)으로 분리하고 `check_raw_artifacts(root, &active_pass)`로 전 노드의 활성 시도를 동적 조회한다. 독립 감사 MINOR 4건(비정규 경로 `./`/`//`/`\` 거부, `ISSUES.tsv` 중복·미등록 노드 거부 및 단일 `Q15-AUDIT` 행 검증, `C06` `service.tsv` 열 개수 검증, `PLAN.json`·계획 디렉터리 호스트 경로 스캔 및 비-UTF-8 fail-closed)을 반영했다.
- 성능(`profile.json`, `f0721445819081b43b9fc12083ac691bf14fd184bb5590f34af107a4f59b6220`): `metroflow-qim-run` 무변경(`c8696ba0d86bcf49db0bee471100b0d4851f403de5e7dab391845461d2000c0a`)으로 `C10/1`의 quiet-host `ABBAAB+6P` 14슬롯(`idle>=0.75`, 폐기 표본 7건 보존)을 승계하고, 재빌드 `metroflow`에서 `fresh_vs_cache_hit_verification_s`를 재측정했다(`idle_120s`: fresh `2.12s` vs hit `0.117s`; `active_26400s`: fresh `10.913s` vs hit `0.122s`).
- `ZIP-LINK`(`zip_link.json`, `e6c4b3e0848d58a4fde970f776c8d7a34e003396791e5e59fffb8b086a70a78c`): `baseline_v1_5_3`(`aa040e1f1f1e`) `tracked=13853`(`sym=6`, `exec=96`, `bytes=1727036971`, `sha=9836eccc5cdc894f36f03a0384d93b48e92bfacb50e4987fb1b72298e3b98881`), `candidate_tree`(`930e7eef84bd`) `tracked=13995`(`sym=6`, `exec=102`, `bytes=1727539119`, `sha=623fef83427a05f7ecead7b05d022bd2dfad8a43a304ebc45d0c56ab177c4829`), 모두 `extra=0`, `missing=0`, `mismatches=0`, `world_writable=0`.
- 후보 동결: `artifacts/q15_release/candidate.sha256`(`8d3dd5670300a0dc3a7186769be6a6e17f173c3d90d421cbf004b8f10e2704d5`, `107`개 활성 항목 전용), `docs/qim/PLAN.json`(`CANDIDATE_READY`, `release_accepted=false`, `a112959cd6439e22aaba291677eff6e5f4c8d1b95ed098a588193e0b3a35d199`).
- `audit.tsv`(`17f7e6bbcf871845e295c288c78bb607d420444828cc2c3dbe325019b0742d49`).

Q15-AUDIT 17f7e6bbcf871845e295c288c78bb607d420444828cc2c3dbe325019b0742d49
