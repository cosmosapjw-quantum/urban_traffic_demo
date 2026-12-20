# C02 1 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `CertifiedTdspGraph`와 `ReverseHFree`의 모든 내부·파생 필드를 비공개로 전환하고 정본 `graph_digest`/`generation`, 원자적 실패 안전 `rebuild_from_expost`, `TripRestart` 그래프 결속을 구현·검증했다. 선행: `C01` 1 `PASS`. 변경 시 `C04`, `C09–C10`, `V01–V03`, `P01–P03`에 영향.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `crates/metroflow-control/src/q10_tdsp.rs`, `tests/q10_route_solver.rs`, `tests/q13_budget.rs`, `results/q14_release/C02/1/api-migration.md`. (외부 `E0616` privacy 검사와 재구축 검사는 `C03` `tests/metroflow_q14_audit.rs`와 함께 검증.)
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: `four_cells()` 정상 상태(`generation=1`, `all_fifo()=true`, `Exact [200,200]`), 무효 입력 `rebuild_from_expost`(`car_free[1]=NaN`) 실패 시 원 상태/세대/다이제스트 보존, 폐쇄 제거 후 `rebuild_from_expost` 성공(`generation=2`, `all_fifo()=false`, `Exact [62,62]`), 구 세대 `ReverseHFree`/다른 target `ReverseHFree`/교차 세대 `TripRestart` 거부, 동일 세대 `1` vs `8`스레드 직렬화 동일성, 외부 crate 직접 변이 시 `rustc` `E0616` (`field is private`) 거부를 모두 확인했다.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: `git research cargo test [--release] --locked --offline -p metroflow-control --test metroflow_boundary --test metroflow_q14_audit --test q10_route_solver --test q10_theory_suite --test q13_budget -- --test-threads=1` (debug 및 release 모두 `rc=0`).
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: 양성 제어 빌드 성공 + `cg.closures[0].clear(); cg.all_fifo = false;` 음성 빌드 `E0616` 거부. `q13_budget` 3/3(`saved.interrupted.lower_s = 999.` 변조가 재계산 결과를 오염시키지 않음을 유지).
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: debug 컴파일+실행 ~10s, 테스트 각 0.01s 이하.
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: API 이행 안내서는 `results/q14_release/C02/1/api-migration.md`. `C03` 완료 후 `C04`(대규모 과거 재생 검산) 진행.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: 직전 `C01` 커밋 `d9c8290ef34d83c043be56d49f582a38921cc089` 원격 일치 확인.
