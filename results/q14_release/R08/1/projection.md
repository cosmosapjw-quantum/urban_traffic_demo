# R08 공간 원장과 속도 투영

## 1. 공간 원장 5열과 버스 전용행 접기(folding) 규칙

물리 링크 수 $n$, 선택적 버스 전용행 수 $b$ (각 전용행 $k$의 부모 링크 $p_k < n$, 엄격 증가 `p_0 < p_1 < ... < p_{b-1}`)에 대해 원시 `state_digests[i].cells`는 길이 $n + b$의 5열 배열(`mass`, `pending`, `entered`, `exited`, `speed`)을 갖는다.

접기 규칙(`qim_spatial.rs`):
- 각 원셀/전용행 모두 개별적으로 `v >= 0`, 유한성, `entered - exited == mass`(정수 언더플로 없음), 직전 프레임 대비 `entered`, `exited` 단조 비감소를 만족해야 한다.
- 전용행 $n + k$를 부모 물리 링크 $p = p_k$에 정확히 1회만 접는다(중복 접기 금지 — `parents` 엄격 증가 검사):
  $$m'_p = m_p + m_{n+k}, \quad q'_p = q_p + q_{n+k}, \quad e'_p = e_p + e_{n+k}, \quad o'_p = o_p + o_{n+k}.$$
- 따라서 접기 후에도 보존 항등식이 성립한다:
  $$e'_p - o'_p = (e_p + e_{n+k}) - (o_p + o_{n+k}) = (e_p - o_p) + (e_{n+k} - o_{n+k}) = m_p + m_{n+k} = m'_p.$$
- 내부 속도 필드 투영(단위 `m/s`, 관측 통행 속도가 아님을 UI에 명시):
  $$v'_p = \begin{cases} \frac{m_p \cdot v_p + m_{n+k} \cdot v_{n+k}}{m_p + m_{n+k}} & \text{if } m_p + m_{n+k} > 0, \\ \max(v_p, v_{n+k}) & \text{if } m_p + m_{n+k} = 0. \end{cases}$$
  (직렬화 시 `-0.0`은 `0.0`으로 정규화한다.)

## 2. 무손실 delta 복원 및 변조 탐지

- **dense/delta 인코딩**: 프레임 0은 `dense` 길이 $n$. 이후 프레임은 직전 프레임 대비 **5열 중 하나라도** 달라진 링크만 `[link_idx, [m, q, e, o, v]]`로 기록한다(중복 인덱스·범위 초과 즉시 거부).
- **순차 복원 검증**: `audit_frames` (순수 Rust)는 프레임 `0..96` 모두에 대해:
  1. `frame.time_s == raw.time_s == 900 * (i + 1)`,
  2. `frame.state_sha256 == raw.sha256`,
  3. 복원된 **5개 열 전체**(`mass`, `pending`, `entered`, `exited`, **그리고 `speed`**)가 독립 접기 계산 결과와 일치(속도는 IEEE-754 `to_bits()` 또는 `1e-12` 이하 오차 없이 정본 연산 순서와 비트 일치),
  4. `total_atoms == sum(mass) == series_per_minute[t][1]`, `total_pending == sum(pending) == series_per_minute[t][2]`.
- **속도·해시 단독 변조 vs 정당한 정지 구간**:
  - `speed`만 변조하거나 `state_sha256`만 변조해도 위 (2)·(3)에 의해 즉시 거부된다.
  - 반대로 마지막 구간 `[85,500, 86,400]` 동안 차량 이동이 전혀 없어 5열이 직전 프레임과 완전히 동일한 **정지 프레임**은 `delta = []`이고 `time_s`가 엄격 증가(`85,500 < 86,400`)하며 `raw["sha256"]`이 실제 `q(86,400)` 상태 해시와 일치하므로 정상 수용한다.
