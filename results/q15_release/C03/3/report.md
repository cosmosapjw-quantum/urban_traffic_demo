# C03 3 PASS

Q15-AUDIT b18d518c63372121c363a9bfdfcaeb2618e08f81fa27034b845dd8ea67bb76b8

- 선행: `C01 2 PASS`(`bf963407cae972726f0499cba4a49dbd585ddfcf72b73cf990ea3cb8d1d966e2`), `C03 2 REOPEN`.
- 수리: `crates/metroflow-control/src/q10_tdsp.rs`의 `TripRestart::compute_seal`에서 `R02/1/identity.md` §1.1의 불변 튜플 `Q` 바깥 일시 경계 필드 8종(`lower_s`, `upper_s`, `env_lower_s`, `frontier_min_s`, `replay_cost_s`, `incumbent_path`, `expansions`, `used_fifo_fast_path`)을 제거해 `Q`와 정확히 일치시켰다. 기존 회귀 시험 `crates/metroflow-control/tests/q13_budget.rs`(`dc7f0a89ffab2c839c834a4d3e5a20d0f50b363e0e4ed6d25c78e45992bf38ac`)는 무변경 유지했고, `q15_c03_restart_ledger.rs`에 경계 폐기 및 `Q` 단일 필드 변조 거부 시험을 추가했다.
- 단위 시험(debug 및 release 전건 통과): `q13_budget` `3/3`, `metroflow_q14_audit` `4/4`, `q14_review` `7/7`, `q15_c02_overflow` `6/6`, `q15_c03_restart_ledger` `4/4`, `q13_gate` `2/2`, `q14_gate` `10/10`.
- 실 라이브 검증(`restart.json` `44295e6c3dfcff502574a0a14e158daef067362c44cf7318f717b5835aa22a44`, `audit.tsv` `b18d518c63372121c363a9bfdfcaeb2618e08f81fa27034b845dd8ea67bb76b8`): `120 s`(`offered=0`, `1244ddee453a6acc01d440234e847e4776c1a6890a4dcf9b22fa23864387c803`) 및 활성 수요 `26,400 s`(`offered=3507, exited=1780, completed=1671, post_exit=109, on_road=1663, pending=64, residual=0`, `732d62871cc4ff6b77665617995a8b1558260b9165866bdf127c475017455fa3`) 모두 정상 재사용, `CACHE-SUM` `999` 거부(`rc=2/2`), `CACHE-SET` `day.json` 누락 거부(`rc=2/2`), `RESTART-TIME`(`30,90,120`/`60,120`/`25500,26100,26400` 해시 완전 일치), 단독 `metroflow qim-ledger` 성공 및 변조 거부 확인.
- 다음 준비 노드: `C04`, `C05`, `C07`.
