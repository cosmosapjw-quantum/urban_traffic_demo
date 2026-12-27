# R02/2 반사실 증서 완전성과 CLI 계층별 검사 순서

## R10 반증 검토 반영 (M1, M2)
`verify`(번들 검사)와 `verify-trace`(원시 추적 검사)의 검사 순서를 엄밀히 분리한다.

1. **`verify-trace` 순서**:
   - 스키마 확인 → `snapshots.len() == 0 → TRACE_EMPTY`(`D02_N07`, `D02_N09`, 최우선)
   - `boundary_ambiguous_count > 0 → BOUNDARY_UNRESOLVED`(`D02_N08`)
   - `dropped_snapshots != 0 → TRACE_END_MISSING` (누락 스냅샷 허용 금지)
   - 관측 창 `final_snapshot` 부재 → `TRACE_END_MISSING`(`D02_N10`)
   - 모든 스냅샷이 정렬된 12간선(`113→589` 필수) 포함 → 누락 시 `RING_INCOMPLETE`(`D02_N12`)
   - `t_s.to_bits() == t_bits`, 단조 시각, 동일 `t_bits`에서 `trigger == "hole_mature" → phase == 0 < merge → phase == 1` → 위반 시 `EVENT_ORDER`(`D02_N13`)
2. **`verify` 번들 순서**:
   - `branches.tsv` 헤더 및 1-indexed 열 `3(fired_mask), 5(P_H0_40500), 7(state_40500_sha256)` 사전 확인
   - `domain.decisions` 부재/공백 → `DECISIONS_MISSING`(`D02_N11`)
   - 사실 진입과 차량 ID 불일치 → `DECISION_IDENTITY`(`D02_N01`)
   - `release_t_s <= prefix_t_s` → `RELEASE_BEFORE_PREFIX`(`D02_N02`)
   - `factual_40500_blocked_heads`: 12간선 `(from, to)` 키별 비공백 `head_id` 완전 대응 → `HEADS_MISSING`(`D02_N03`)
   - `(fired_mask & !mask) != 0` → `FIRED_NOT_SELECTED`(`D02_N04`)
   - `(Y=0 ∧ P_H0=1)` 또는 `(Y=1 ∧ prevention_proved=1)` → `PREDICATE_CONTRADICTION`(`D02_N05`)
   - `state_40500_sha256` 비64-lowercase-hex → `STATE_SHA_INVALID`(`D02_N06`)
   - `Y=0` 분기 배출 근거 누락 분리(`D02_N15`): 미관측 `?` / 누락은 `HOLD`(미완료), `prevention_proved=1`로 허위 기재하면서 `86400/108000` 근거가 빠지면 `DRAIN_EVIDENCE_MISSING` 거부.
   - 완전표 `2^n` SOS DP 재계산 불일치(예: Q16 표에서 `130` 삭제) → `MINIMAL_FAMILY_INCOMPLETE`(`D02_N14`).
- Lean 범위: `r02_empty_trace_precedes_ambiguous_boundary`, `r02_contradiction_rejected`(함의 `ph0 → y`는 Rust 물리 판정에서 도출).
