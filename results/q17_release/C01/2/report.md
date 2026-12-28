# C01 2 REOPEN

C10/1 후보 게이트 검증(`metroflow-q17-release-gate --root .`)에서 `CANDIDATE_MISMATCH / approval.candidate / QIM plan identity` (`rc=2`) 결함이 발견되었다. 근본 원인은 `C01/1`(`759bbf74`)이 `qim_plan.rs:200`의 `else if p["version"] == "1.5.6"` 분기만 추가하고 다음 9개 `metroflow-control` 파일의 `"1.5.0".."1.5.5"` 릴리스 라인 목록에서 `"1.5.6"`을 누락한 것이다.

- `crates/metroflow-control/src/qim_plan.rs` (L30, L51, L116)
- `crates/metroflow-control/src/qim_grid_run.rs` (L122)
- `crates/metroflow-control/src/bin/metroflow-release-audit.rs` (L227)
- `crates/metroflow-control/src/bin/metroflow-archive-port.rs` (L87, L118)
- `crates/metroflow-control/src/bin/metroflow-q08-validate-design.rs` (L230)
- `crates/metroflow-control/src/bin/metroflow-validate-proof-shape.rs` (L31)
- `crates/metroflow-control/tests/q08_archive_port.rs` (L70)
- `crates/metroflow-control/tests/cli.rs` (L430)
- `crates/metroflow-control/tests/q08_convergence_dag.rs` (L55)

`metroflow-rust`는 `metroflow-control`에 의존하지 않으며 4종(`metroflow-qim-run`, `metroflow-qim-luti-step`, `metroflow-morph-city`, `_metroflow_rust.so`)과 `example/*`, `frontend/*`는 바이트 불변이다. `C10/1`(`5d49d1a9`)은 append-only 역사 기록으로 보존하고, `C01/3 → C02/2 → C07/2 → C08/2 → C09/2 → C10/2`를 갱신된 `metroflow-control` 실행기(`installed.sha256=559810f7...`)로 재검증·재봉인한다.
