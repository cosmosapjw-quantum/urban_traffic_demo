# P01 1 PASS

- 선행: `V03 1 PASS`(`290bc39034f932c7d85b9686b0ea4f3eb09370be8517e661375d671391b748b9`, 커밋 `636e57ee2fd3b073fd2fac9c0caf482126449a52`, 트리 `0b53bb3267e6c62f1f44d822876157fef2711e4a`).
- 보호 PR #45: `https://github.com/cosmosapjw-quantum/urban_traffic_demo/pull/45` (`product CI` 실행 `51982016792` — `python frontend tests`, `rust workspace tests`, `ci gate` 모두 `SUCCESS`).
- 일반 병합(`--admin`/force-push 없음, `2026-12-26T17:32:33Z`): `main` 병합 커밋 `0486d21fcf94148e279e7f0398934113624830c7`, 트리 `0b53bb3267e6c62f1f44d822876157fef2711e4a` (`V03` 트리와 정확히 일치).
- 병합 후 `main` CI: 실행 `51983139340` (`https://github.com/cosmosapjw-quantum/urban_traffic_demo/actions/runs/51983139340` — 3개 작업 모두 `SUCCESS`).
- 병합 트리 재검증: `metroflow q15 --require-approved` 통과(`candidate=8d3dd5670300a0dc3a7186769be6a6e17f173c3d90d421cbf004b8f10e2704d5`, `approval=d44d567aea507e7671b8d81284150f838c4860ff6ca643bb39f33fc91f22f516`).
- 게시 증거 브랜치: `research/metroflow-q15-publication-evidence` (`merge.json` `09cdc9402069f306bf69c9d5d9446b0140600c7398a1552f14c65b21fb132d67`).
