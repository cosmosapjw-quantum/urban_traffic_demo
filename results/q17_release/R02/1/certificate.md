# R02 반사실 증서의 완전성과 독립 판정

## 정의 및 최소 신뢰 입력
독립 검증기 `V_causal`가 신뢰하는 최소 입력 집합은 다음으로 제한한다:
`(executable_sha256, manifest_sha256, mm_sha256, prefix_bin_sha256, prefix_time_s, factual_trace, branch_traces[0..2^n-1], drain_receipts[F])`.
생성기가 기록한 요약 필드(`p_b`, `p_h0`, `Y`, `prevention_proved`, `min_sufficient_masks`, `crosscheck_ok`)는 **참고 주장**으로만 취급하며 원시 간선·사건·배출 기록으로부터 독립 재계산한다.

## 검사 순서 및 거부 공리
1. **빈 추적 우선(Lean `r02_empty_trace_precedes_ambiguous_boundary`)**: `snapshots.len() == 0`이면 `boundary_ambiguous_count`와 무관하게 `TRACE_EMPTY`를 먼저 반환한다(`D02_N07`, `D02_N09`).
2. **모호 경계/종단 누락**: `boundary_ambiguous_count > 0 → BOUNDARY_UNRESOLVED`(`D02_N08`), 관측 창 최종 스냅샷 부재 `→ TRACE_END_MISSING`(`D02_N10`).
3. **고리 완전성 및 사건 순서**: 모든 스냅샷이 정확히 12개의 정렬된 표적 간선(`113→589` 필수)을 포함해야 하며(`RING_INCOMPLETE`, `D02_N12`), 동일 `t_bits`에서 `hole_mature`(phase 0)가 병합(phase 1)보다 선행해야 한다(`EVENT_ORDER`, `D02_N13`).
4. **기회·발동·판정 무결성**:
   - `decisions` 부재 `→ DECISIONS_MISSING`(`D02_N11`); 사실 진입과 결정 차량 ID 불일치 `→ DECISION_IDENTITY`(`D02_N01`).
   - `release_t <= prefix_t` `→ RELEASE_BEFORE_PREFIX`(`D02_N02`).
   - `factual_40500_blocked_heads` 부재/불완전(12대) `→ HEADS_MISSING`(`D02_N03`).
   - `fired_mask & !selected_mask != 0` `→ FIRED_NOT_SELECTED`(`D02_N04`).
   - `Y=0 ∧ P_H0=1` 모순(Lean `r02_contradiction_rejected`) `→ PREDICATE_CONTRADICTION`(`D02_N05`).
   - `state_40500_sha256` 비64-hex/공백 `→ STATE_SHA_INVALID`(`D02_N06`).
   - `Y=0` 분기의 배출 근거 누락 `→ DRAIN_EVIDENCE_MISSING`(`D02_N15`).
   - 포함 극소 충분/예방/깨기 해 누락(예: Q16 표에서 `130` 삭제) `→ MINIMAL_FAMILY_INCOMPLETE`(`D02_N14`).

## 복잡도 및 구현 대응
- 복잡도: 추적 검증 `O(|snapshots| × 12)`, 완전표 검증 `O(n · 2^n)`.
- 구현: `C02` (`crates/metroflow-control/src/q17_causal.rs`, `metroflow-q17-causal`).
- 한계: 원시 이력이 존재할 때의 증서 완전성이며 물리적 개입 합법성 자체는 `R08`과 결합 검증한다.
