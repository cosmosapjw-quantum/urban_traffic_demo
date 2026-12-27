# C01 1 PASS

- `ExPostGraph::validate`를 `crates/metroflow-control/src/q10_theory.rs`에 추가해 `replay_path`와 `CertifiedTdspGraph::from_expost`가 공통 도메인 검사를 수행하도록 통합했다.
- 디버그·릴리스 모두 `q13_budget` 3/3, `q14_review` 7/7, `q15_c02_overflow` 6/6, `q16_c01_graph_domain` 3/3 통과(14개 변이 + 4개 질의 경계 모두 panic 없이 `Err` 반환).
- 100셀 200회 비용: release `raw=4513 ns/call`, `compiled=2871 ns/call` (`1.572x`); debug `raw=78433 ns/call`, `compiled=24658 ns/call` (`3.181x`).
- 선행 커밋: `ef5a315bc7537af4a4c7f1d6285d4ceeca1b5b15`, `q10_theory.rs` diff SHA-256: `623ddd83f660081b06cf2d2dce8258d87eaa0317cda2b9787bb61cb0a87ba3b8`.

Q16-PARENTS R10@1@782f46e7460ad7cd1f7a6fda830be245a513ddf86506ba222517fce9d0d3566f
Q16-AUDIT 7e78a33d4c852e109be8ff42fec9e58311aedc06813416de8649b5b41437ca21
