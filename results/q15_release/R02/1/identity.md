# R02 원 질의의 동일성과 공개 재생의 정의역

## 1. 정의: 두 종류의 재시작 계약 분리

본 연구는 **여행 질의 재시작 토큰(`TripRestart`)**과 **시뮬레이션 체크포인트 재시작(`QIMSTAT4/5` + `save_receipt.json`)**을 엄격히 분리한다.

### 1.1 여행 질의 재시작 토큰(`TripRestart`)
불변 질의 정체성 튜플을 다음과 같이 정의한다.
$$Q = (\text{schema},\ \text{input\_digest},\ \text{graph\_digest},\ \text{trip\_id},\ \text{start},\ \text{target},\ \text{offer\_bits},\ \text{domain},\ \text{previous\_budget},\ \text{interrupted\_status})$$
여기서 `schema = "metroflow.trip-restart.v2"`, `offer_bits = t0.to_bits() : u64`(−0.0/+0.0 구분 포함, 단 입력 검증에서 `t0 >= 0.0 && t0.is_finite()` 요구), `domain ∈ {SimpleCell, Walk}`, `interrupted_status.is_unresolved() == true`.
봉인 해시: `query_seal = SHA256(canonical_encoding(Q))`.

### 1.2 시뮬레이션 체크포인트 재시작(`QIMSTAT4/5`)
불변 실행 정체성 튜플:
$$S_{\text{ckpt}} = (\text{manifest\_sha256},\ \text{mm\_identity},\ \text{run\_spec},\ \text{step\_s\_bits},\ \text{checkpoint\_s\_bits},\ \text{state\_sha256})$$
여기서 `state_sha256 = SHA256(checkpoint.bin)`이며 `0 < checkpoint_s < end_s`. 재개 시 이전 영수증의 누적 통계(`vehicles.offered`, `vehicles.completed`, `persons.*`, `cargo_kg`, `road_totals`)는 **상태 자체가 이미 carry-in으로 보유**하고 있으므로 이전 영수증 요약과 재개 영수증 요약을 절대 합산해서는 안 된다.

## 2. 정리와 증명

### 정리 R02.1 (재시작 동등성과 변조 차단)
`TripRestart`가 비공개 원본 필드와 `query_seal`을 생성 시(`capture`) 고정하고, 역직렬화(`Deserialize`)와 실행(`restart`) 양쪽에서 (a) 공개 필드(`input_digest`, `previous_budget`, `interrupted.{trip_id, domain, status}`)와 비공개 원본 필드의 완전 일치, (b) `query_seal == SHA256(canonical_encoding(Q))`, (c) `graph.graph_digest() == orig_graph_digest`를 모두 요구한다면:
1. 무변조 토큰의 `restart(graph, digest, new_budget)`는 동일 문제 $(g, q, \text{domain})$를 `new_budget`으로 처음부터 실행한 `solve_batch(&[q], domain, new_budget)`와 비트 동일하다.
2. 단일 필드 변조(메모리 내 `token.interrupted.domain = Walk` 포함), JSON 재직렬화 변조, 서로 다른 두 질의 토큰 간 필드/해시 교환, 그래프 세대 변경 모두 `Err`로 차단된다.

**증명.** `capture`가 `solve_trip_inner`의 결정론적 입력인 `(g, trip_id, start, target, offer_bits, domain)` 전부를 `query_seal`과 비공개 필드에 결속한다. 공개 필드가 수정되더라도 `restart`는 비공개 원본과 불일치함을 즉시 거부한다. 역직렬화 시 외부 JSON의 필드와 `query_seal`을 동시에 바꾸지 않고는 통과할 수 없으며, 원본 요청 검증 호출 시 `input_digest`/`graph_digest`/`trip_id`/`domain` 대조로 이중 방어된다. 통과 시 호출되는 `solve_batch`는 오직 검증된 원본 튜플만 소비하므로 새 실행과 동일하다. $\square$

*설계 주의*: 기존 `q14_review.rs`의 `token.interrupted.domain = Walk;`가 컴파일 오류 없이 실행되어 **런타임 `Err` 반환**으로 실패하도록 `pub interrupted: TripSolveResult` 가시성을 유지한다(컴파일 거부를 해결로 집계하지 않음).

### 정리 R02.2 (공개 `ExPostGraph` 후속 목록 순열 불변성 및 인덱싱 선행 순서)
모든 셀 $u \in [0,n)$에 대해 `succ[u]`의 임의 순열 $\pi_u$를 적용해도 합법 경로 판정과 `replay_path` 반환값은 불변이다.

**증명.** 회전 $(u, v)$의 합법성은 집합 소속 $v \in \text{set}(\text{succ}[u])$으로 정의되며 순서와 무관하다. `ExPostGraph::succ`는 공개 필드이므로 정렬을 가정하는 `binary_search` 대신 선형 `contains(&(v as u32))`(또는 검증 후 생성된 내부 정렬 복사본)을 써야 한다. $\square$

### 인덱싱 전 필수 검증 순서 (`replay_path`)
1. 그래프 차원 불변식: `n_cells > 0 && succ.len() == n_cells && car_free.len() == n_cells && windows.len() == n_cells` (`bin_delays.len() == 1440`).
2. `!path.is_empty()` 및 `t0.is_finite() && t0 >= 0.0`.
3. `start < n_cells && target < n_cells`.
4. `path.iter().all(|&c| c < n_cells)` (모든 슬라이스 인덱싱 이전에 완료).
5. `path[0] == start && *path.last().unwrap() == target`.
6. `domain == SimpleCell`이면 셀 중복 금지(`HashSet`).
7. 모든 인접 쌍 $(u, v)$에 대해 `u32::try_from(v)` 변환 및 `succ[u].contains(&v_u32)`.
8. 순차 `t = through(c, t)` 및 유한성 확인 후 `(t - t0).max(0.0)`.

## 3. 최소 반례

- 도메인 변조(`B01`): `SimpleCell`(103 s) 중단 토큰에서 `token.interrupted.domain = Walk` 변경 시 v1.5.3이 `61.0 s Exact` 반환.
- 무정렬 회전(`B01`): `succ[0] = [2, 1]`, 경로 `[0, 2]`에서 `binary_search`가 `Err("disallowed turn in path")` 반환(컴파일 경로 `2.0 s`).
- 범위 밖 시작(`B01`): 2셀 그래프 `[2, 1]`, `start=2`에서 `self.succ[w[0]]` panic(`q10_theory.rs:304:26`).
- 정상 대조: `SimpleCell` `103.0 s`와 유효한 `Walk` 새 질의 `61.0 s` 모두 보존.
- 재개 이중 계상 반례: 60 s 저장 시 `vehicles.offered = [100]`, 120 s 재개 시 `vehicles.offered = [250]`(누적). 둘을 더하면 `350`으로 잘못 계상됨(정답 `250`).

## 4. 구현 대응 및 한계

- `C03`에서 `q10_tdsp.rs`(`TripRestart`), `q10_theory.rs`(`ExPostGraph::replay_path`), `q10_tdsp.rs`(`CertifiedTdspGraph::replay_path`), `v1_qim_engine.rs`(`qim_save_state`/`qim_resume_state`) 구현.
- 한계: 호출자가 신뢰하지 않는 외부 저장소의 `TripRestart` JSON을 내부 해시까지 통째로 재작성할 경우, 원본 요청 튜플 `(input_digest, trip_id, start, target, offer_bits, domain)`과 대조하는 추가 검증기(또는 새 질의 시작)가 필요하다.
