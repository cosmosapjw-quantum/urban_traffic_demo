# R10 1 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `R01–R09`의 모든 명제·가정·증명·반례·실행 검산기·허용오차·예산을 통합 표(`claims.tsv`) 및 동결 계약(`contract.md`)으로 확정하고 핵심 유한 불변식을 Lean 4.36.0 `MetroflowQim.Q14`로 형식 증명했다. 선행: `R09` 1 `PASS`. 변경 시 `C01–C10`, `V01–V03`, `P01–P03` 전체에 영향.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `formal/metroflow_qim_theorems/MetroflowQim/Q14.lean`, `Q14CheckAxioms.lean`, `results/q14_release/R10/1/{contract.md,claims.tsv}`. 기존 Lean 3모듈(`Theorems`, `Q10Theorems`, `Q13`) 무변경.
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: 형식 증명 11개 정리(`atomicRebuild_err_preserves`, `atomicRebuild_ok_advances`, `cache_rejects_stale_generation`, `openInterval_inflates`, `openInterval_mono`, `openInterval_idemp`, `wait_for_cycle_no_first_move`, `pigeonhole_list_sum`, `internal_transfer_preserves_clearance_sum`, `observe_preserves_state`, `busrow_fold_conserves`)와 수기·실측 검증 범위를 `contract.md` 및 `claims.tsv`에 분리 기재했다.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: `formal/metroflow_qim_theorems`에서 `lake build MetroflowQim.Q14` (`rc=0`, 3 jobs, 경고 0), `lake env leanchecker MetroflowQim.Q14` (`rc=0`), `lake env lean MetroflowQim/Q14CheckAxioms.lean` (`rc=0`).
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: 전 정리 표준 axiom(`propext`, `Classical.choice`, `Quot.sound`)만 사용(`sorryAx` 0건, 사용자 axiom 0건). `cache_rejects_stale_generation`과 `observe_preserves_state`는 axiom 0개.
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: Lean 빌드 완료(3 jobs), 오류/경고 0.
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: `R01–R10` 전 노드 `PASS` 완료. 이제 `C01`(이전 승인 보존과 새 버전 분기) 진입 가능.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: 직전 `R09` 커밋 `5853227db6db4f2d97d8a41d4d86c68b006c956d` 원격 일치 확인.
