# C03 1 PASS

## 판정

- 질문과 범위: `TripRestart` `query_seal` 봉인, 공개 `ExPostGraph::replay_path`/`CertifiedTdspGraph::replay_path` 무정렬 회전·인덱싱 전 검증, 체크포인트 분할 `--digest-times` 병합(`RESTART-TIME`), 순수 Rust 원장·캐시 검증기(`qim_exec_replay.rs`, `CACHE-SUM`/`CACHE-SET`/`RUST-LEDGER`), 얇은 Python 프런트엔드(`tools/metroflow_exec.py`)를 구현·검증했다.
- 핵심 결과:
  - 단위 시험: `q15_c03_restart_ledger` debug 4/4, release 4/4; `q14_gate` 10/10; `q15_c02_overflow` 6/6.
  - `closure0` `120 s` 기준선(`offered=0`, `1244ddee...`) 및 활성 수요 `26400 s`(`offered=3507, exited=1780, completed=1671, post_exit=109, on_road=1663, pending_entry=64, residual=0`) 양쪽에서 정상 적중, `CACHE-SUM`(`999`) 거부, `CACHE-SET`(`day.json` 누락) 거부, `RESTART-TIME`(`30,90,120`/`60,120`/`25500,26100,26400` 전 해시 일치), `--digest-times` 및 `--render-html` 사전 거부, Python 없는 단독 `metroflow qim-ledger` 성공 및 변조 거부를 모두 통과했다.
- 다음 준비 노드: `C04, C05, C07`.

Q15-AUDIT 2c1690b2c2a4fd98eecc29a6542d0d31c46094f4f48379d6503240acc273ceca

## 재현

- 산출물: `results/q15_release/C03/1/restart.json` (`6c79d7c414e7a62d99a7ade25563ae5c5e3a13e840cfc4de881136e206fc9a6c`), `results/q15_release/C03/1/audit.tsv` (`2c1690b2c2a4fd98eecc29a6542d0d31c46094f4f48379d6503240acc273ceca`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|C01|2|bf963407cae972726f0499cba4a49dbd585ddfcf72b73cf990ea3cb8d1d966e2|migration.json faefd3812256a45537e8ec8dea3c56142c8a32fe01b39efcfe05a6651ed85420|
