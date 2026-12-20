# V01 1 FAIL

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `C10 3 PASS`(`e41621f592ca361603400745e789928808b131cd`, 후보 핀 `4bd8abff177ab998928ed21c54d2f551a4f6151f179a9d06a7f279edda768879`)에 대한 격리 클린룸 `debug` 작업공간 시험 중 213개 시험 바이너리 가운데 2개 실패를 적발했다.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `e41621f592ca361603400745e789928808b131cd` 깨끗한 `git archive` 전개본.
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: 실패한 두 시험은 `q08_property_invariants`와 `q09_lean_and_property_v2`이며, 공통 근본 원인은 `crates/metroflow-rust/src/q08_proof_audit.rs:630`(`R06_absorbing_cycle_deadlock_witness`)다. 해당 검사는 과거 비보호(`cycle_guard_causal=false`) 3셀 흡수 고리 교착 반례를 전제하고 동결된 `Q09` `property_results_v2.json`과 정확 일치를 요구하는데, `Q14`(`C06`)가 `QimConfig::new(QimLaw::KinematicWave)` 기본값을 `cycle_guard_causal=true`로 전환함에 따라 120건 중 91건에서 `CycleGuard::Causal`이 교착을 해소(차량 이동·완료 발생)해 91건 불일치로 실패했다. 나머지 10개 군집(`R01..R05`, `R07..R10_D`)과 `R12`는 기본 `cycle_guard_causal=true`에서 모두 통과했다.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: `cargo +stable test --workspace --locked --offline --no-fail-fast -- --test-threads=1` (`rc=1`, 211 passed suites, 2 failed targets: `q08_property_invariants`, `q09_lean_and_property_v2`).
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: 기대 실패 0건, 관측 91건(`cycles_checked=1544`, `failures=91`).
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: 클린룸 `debug` 시험 소요 약 `17m0s` (`--test-threads=1`).
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: `q08_proof_audit.rs`는 `metroflow-qim-run` 시뮬레이션 경로에서 호출되지 않으나 후보 핀(`candidate.sha256`) 포함 파일이므로 `C10 4 REOPEN` → `R06` 비보호 조건 명시 → `C10 5 PASS` 재동결 → `V01 2` 전체 클린룸 재실행으로 처리한다.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: 직전 원격 커밋 `e41621f592ca361603400745e789928808b131cd`. 실패 증빙을 숨기지 않고 보존한다.
