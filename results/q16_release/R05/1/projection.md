# R05 원시 투영의 일대일 대응과 화면 게시 조건

- **정의 (시간 집합)**: 정규 관측 계획은 $T = \{900k\}_{k=1}^{96}$ (`--legacy-95`는 $k=1..95$ 명시 호환 한정). 원시 셀 수는 $N + |P|$ (`N = link_count`, `P = transit_row_parent_links`, 엄격 단조 증가).
- **정리 R05.1 (1대1 대응 및 접기 전 원시 셀 무결성)**:
  1. `day.state_digests.len() == sp.frames.len() == |T|` (`96 == 96`, 초과 97번째 중복 금지)이며 각 `i`에서 `raw[i].time_s == frame[i].time_s == 900(i+1)`이고 `raw[i].sha256 == frame[i].state_sha256`(소문자 64-hex).
  2. 전용차로 접기 **이전** 모든 원시 셀 $c \in [0, N+|P|)$에서 `mass, pending, entered, exited`가 정확한 비음수 정수(`u64 <= 2^53-1`), `entered - exited == mass`, 프레임 간 `entered/exited` 단조 비감소.
  3. 접기 규칙: `m_sum = m0 + mb`, `v_fold = (m0*v0 + mb*vb)/m_sum` (`m_sum > 0`) 또는 `max(v0, vb)` (`m_sum == 0`). `frame[0]`은 `dense`, 이후는 `dense` 또는 중복 없는 `delta`를 직전 상태에 귀납 적용해 독립 재산출 배열 및 `total_atoms`, `total_pending`, `max_atoms`, `nonempty_links`, `series_per_minute`와 비트 일치.
- **HTML 상태 기계**:
  `INIT → STAGED_PENDING_HTML(pending-<key>) → RENDERED(Python -I) → VERIFIED_PUBLISHED(entries/<key>) → REUSED`.
  - 직접 `--render-html`(즉 `--pending-html` 및 `--html-file` 둘 다 없음)은 실행 전 거부(`rc=2`, `entries/` 무오염).
  - `VERIFIED_PUBLISHED` 전이 직전 `audit_html_against_receipts` + `verify_cache_entry_strict` 통과 필수; 캐시 적중(`REUSED`) 시에도 동일 검증 재실행.
  - 동시 확정: `flock` 아래 선행 확정자가 이미 `VERIFIED`이고 검증 통과 시 중복 확정자는 스테이징을 정리하고 검증 결과를 반환한다.
- **최소 반례**: 97번째 중복 `state_digests`, 접기 전 `entered=[0,2]`(합계 불변), 소수 `entered=[0.5,1.5]`, 직접 `--render-html` 후 `view.html` 누락 성공(`A03`).
- **복잡도**: 96프레임 원시 검증 $O(96(N+|P|))$.
- **구현 대응·유효 범위**: `qim_frame_audit.rs`, `qim_spatial.rs`, `qim_exec_replay.rs`.
