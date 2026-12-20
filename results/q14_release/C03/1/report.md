# C03 1 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `ExPostGraph::through`와 `CertifiedTdspGraph::through`의 폐쇄 끝점 반올림 불일치(`60 s` vs `160 s`)를 정본 직접 끝점 대입 및 동일 IEEE-754 연산 순서로 통일하고, 공유 함수를 호출하지 않는 독립 정렬 구간 순회 검산기와 3자 비트 일치를 입증했다. 선행: `C01` 1 `PASS`. 변경 시 `C04`, `C09–C10`, `V01–V03`, `P01–P03`에 영향.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `crates/metroflow-control/src/q10_theory.rs`, `crates/metroflow-control/tests/metroflow_q14_audit.rs`, 기존 `tests/metroflow_boundary.rs`(무변경).
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: `closure_open_exact` 및 `ExPostGraph::open_at` 추가(끝점 `x` 직접 반환, 무효/음수 입력 `NaN`), `ExPostGraph::load` 유한성 검사 강화, `ExPostGraph::through`를 `u = open_at(c, t); d = delay_at(c, u); v = (u + free) + d; open_at(c, v)`로 고정, `CertifiedTdspGraph::{open_exact, through}`도 음수/비유한 시각에서 `NaN` 반환하도록 통일.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: `git research cargo test [--release] --locked --offline -p metroflow-control --test metroflow_boundary --test metroflow_q14_audit --test q10_route_solver --test q10_theory_suite --test q13_budget -- --test-threads=1` (debug 및 release 모두 `rc=0`).
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: (1) `t0 = 1 - 2^-48`, `b = next_down(59.0)`에서 `ExPostGraph::replay_path`, `CertifiedTdspGraph::replay_path`, `independent_replay`, `solve_batch` 모두 비트 단위로 `160.0 s` 일치. (2) 35개 중첩·인접·`factor>0` 혼합 폐쇄, `next_down`/`boundary`/`next_up`, `0.0 s`, `86,400.0 s`, 마지막 구간 `1439`, `NaN`/`inf`/음수 거부 모두 통과. (3) 기존 `metroflow_boundary.rs` 2/2 (`76.49999999985448 s`) 무변경 통과.
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: 테스트 각 `0.01s` 이하, 비트 오차 `0 ULP`.
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: `C02`·`C03` 완료로 `C04`(인증 및 과거 정책 재생 `801,164`건) 실행 가능.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: 직전 `C01`/`C02` 커밋 직후 순차 커밋·푸시 대상.
