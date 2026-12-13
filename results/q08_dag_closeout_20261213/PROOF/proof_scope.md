# Q08 PROOF 범위 및 형식 증명 경계

- **실행 커널**: Rust 프로덕션 커널(`V1Road::qim_step`, `qim_check`, `qim_no_sink_before`, `v1_capacity::{factors,budgets}`, `v1_lock_graph::Graph`, `PhaseWindow`, `v1_journey::fsum`).
- **무작위 속성 검증**: 11개 정리 군 × 1200회 결정론적 시드 시행 = **13200회 시행**, 유효 전제 하 실패 **0건**.
- **축소 반례(counterexamples)**: 전제 위반 시 커널 거부·분리 경계 5건(`C01`~`C05`)을 `counterexamples.json`에 보존.
- **형식 증명(S4 Lean 4) 경계**: 기계 검증된 형식 정리는 **0 / 5**건이며, 아래 5개 의무 정리는 모두 `UNVERIFIED_FORMAL_PROOF` 상태다. 속성 시험 통과를 형식 증명으로 치환하지 않는다.

| 정리 ID | 대상 명제 | 속성 검증 | Lean 4 형식 증명 |
| --- | --- | --- | --- |
| `R02.1` | 원자-홀 보존 법칙 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R03.1` | Kahan/Shewchuk 구간 합산 오차 경계 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R04.1` | FIFO 폐쇄-대기 단조성 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R05.2` | 신호 경계 지평선 건전성 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |
| `R08.2/R09.1` | 버킷 분할 보존 법칙 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |
