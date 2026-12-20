# C10 4 REOPEN

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `V01 1 FAIL`(`10eccdb79897650bef029290f5d2b9576985523bf455753aead6ed240ae7ba35`)에서 적발된 `crates/metroflow-rust/src/q08_proof_audit.rs:630`(`R06_absorbing_cycle_deadlock_witness`)의 과거 비보호 교착 전제 충돌을 수리하고 후보 핀을 재동결하기 위해 `C10`을 재개한다.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `e41621f592ca361603400745e789928808b131cd`. `C10/1/profile.json`(`da90015f8130ecf98d3aeec6d7ebde551ac33aff03708b133cae77ba69f15666`)과 시뮬레이션 물리 코드(`metroflow-qim-run`, `v1_qim_cycle_guard.rs`)는 무변경이다.
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: `run_r06_absorbing_cycle_deadlock` 내부에만 `cfg.cycle_guard_causal = false;`를 명시해 역사적 비보호 3셀 흡수 고리 반례를 보존한다(`Q14` 기본 `CycleGuard::Causal`은 `q14_cycle_guard`에서 별도 검증).
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: `q08_property_invariants`, `q09_lean_and_property_v2` (`e41621f5`에서 91건 실패 재현).
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: `C10 5`에서 debug/release 양 프로필 통과, `3,600 s` 시뮬레이션 비트 동치 스모크, 후보 핀 재동결을 확인한다.
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: 테스트 픽스처 격리 수리(성능 벤치마크 재실행 불요).
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: 다음 실행 노드는 `C10 5 PASS`. 이후 `V01 2`를 처음부터 재실행한다.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: 직전 원격 커밋 `e41621f592ca361603400745e789928808b131cd`.
