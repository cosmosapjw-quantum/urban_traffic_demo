# Q08 PROOF 범위 및 형식 증명 경계

- **실행 범위**: 10개 정리 군(`R01`~`R07`, `R09`, `R10_Z`, `R10_D`)은 Rust 프로덕션 커널(`V1Road::qim_step`, `qim_check`, `qim_no_sink_before`, `v1_capacity::{factors,budgets}`, `v1_lock_graph::Graph`, `PhaseWindow`, `v1_journey::fsum`)을 직접 실행하며, `R08`은 독립 도보·좌석 장부 참조 모델을 검증한다.
- **무작위 속성 검증**: 11개 정리 군 × 1200회 결정론적 시드 시행 = **13200회 시행**, 유효 전제 하 실패 **0건**.
- **축소 반례(counterexamples)**: 커널 실행 반례 3건(`C01`~`C03`)과 부동소수점·CFL 해석 반례 2건(`C04`~`C05`) 총 5건을 `counterexamples.json`에 보존.
- **형식 증명(S4 Lean 4) 경계**: 기계 검증된 형식 정리는 **0 / 5**건이며, 아래 5개 의무 정리는 모두 `UNVERIFIED_FORMAL_PROOF` 상태다. 속성 시험 통과를 형식 증명으로 치환하지 않는다.

| 정리 ID | 대상 명제 | 속성 검증 | Lean 4 형식 증명 |
| --- | --- | --- | --- |
| `R02.1` | 원자-홀 보존 법칙 (`R02`) | 1200/1200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R03.1` | Kahan/Shewchuk 구간 합산 오차 경계 (`R09`) | 1200/1200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R04.1` | FIFO 폐쇄-대기 단조성 (`R03`/`R04`) | 1200/1200 통과 / 1200/1200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R05.2` | 신호 경계 지평선 건전성 (`R04`) | 1200/1200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R08.2/R09.1` | 버킷 분할 보존 법칙 (`R02`/`R08`) | 1200/1200 통과 / 1200/1200 통과 | `UNVERIFIED_FORMAL_PROOF` |
