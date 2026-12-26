# V01 1 FAIL

- 선행: `C10 1 PASS`(`a820ffefa8cef8ca1674d2a04a017ac85f434766`, 후보 핀 `74f37367073a05f3a4e346d5a8f8b2a1422cb0116d4074e0d612a1e51426b29f`).
- 실패 사실: 깨끗한 `git archive HEAD` 격리 트리에서 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=4` 실행 결과 `1,414 passed, 1 failed, 22 ignored`(`rc=101`, `rust_debug.log` SHA-256 `fca2485dcd87cc2a7fe7cdbb878e0117aaa75adb767da73fb4899a482da3c334`).
- 유일 실패 시험: `crates/metroflow-control/tests/q13_budget.rs:135-137`(`restart_discards_old_bounds_and_threads_preserve_rows`) — `TripRestart query_seal mismatch (mutated original query or domain)`.
- 근본 원인 귀속: `C03`(`crates/metroflow-control/src/q10_tdsp.rs`)가 `R02/1/identity.md` §1.1의 불변 튜플 `Q` 범위를 넘어 재시작 시 폐기 대상인 일시 경계 필드(`lower_s`, `upper_s`, `env_lower_s`, `frontier_min_s`, `replay_cost_s`, `incumbent_path`, `expansions`, `used_fifo_fast_path`)까지 해시에 포함했다.
- 조치: 기존 회귀 시험 `q13_budget.rs`를 수정·삭제·약화하지 않고 본 `V01 1 FAIL` 증거를 보존한 채 `C03`을 `REOPEN`하고 영향 자손(`C03..C10`)을 재검증한다.
