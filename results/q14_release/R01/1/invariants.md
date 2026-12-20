# R01 그래프 불변식과 캐시 소유권

## 1. 원본 $G$와 컴파일 결과 $F(G)$의 불변식 $\mathcal{I}_{\text{graph}}$

원본 `ExPostGraph` $G = (n, \text{succ}, \text{car\_free}, \text{windows}, \text{bin\_delays})$와 컴파일된 `CertifiedTdspGraph` $F(G)$의 관계를 다음과 같이 정의한다. 모든 `CertifiedTdspGraph` 필드는 외부에서 **비공개(private)**로 전환한다.

- **위상 CSR**: `fwd_offsets`, `fwd_edges`는 `G.succ`의 정렬·중복제거 여부와 무관하게 각 행이 정렬된 정방향 CSR이며, `rev_offsets`, `rev_edges`는 그 정확한 전치 그래프다(`(u, v) \in \text{fwd} \iff (v, u) \in \text{rev}`).
- **폐쇄 합집합**: `closures[c]`는 `G.windows[c]` 중 `f <= 0.0`, 유한, `a < b` 구간만 추출해 `[a, b)` 반열린 구간을 정렬하고 닿거나 겹치는 구간(`a <= last.1`)을 병합한 서로소 단조 리스트다.
- **지연표 및 포락선**: `delay_row_idx`/`delay_rows`는 1,440개 60초 구간 지연표의 압축 저장이며(`u32::MAX`는 전 구간 0 지연), `env_row_idx`/`env_rows`는 각 셀 $c$와 구간 $k$에 대해 $\text{env}_{c,k} = \inf_{t \ge 60k} \text{through}_c(t)$를 충족하는 하한 포락선이다.
- **FIFO 판정**: `is_fifo_cell[c]`는 모든 구간 경계에서 단조성(비감소)이 성립할 때만 `true`이며, `all_fifo = \bigwedge_c \text{is\_fifo\_cell}[c]`, `non_fifo_cell_count = |\{c : \neg \text{is\_fifo\_cell}[c]\}|`.
- **정본 세대 식별자**:
  - `graph_digest`: 형식 태그(`"metroflow.tdsp.graph.v1"`), `n_cells`, 정방향/역방향 CSR 바이트, `car_free`와 `min_free_s`의 IEEE-754 `to_bits()`, 정규화된 `closures`의 `(a.to_bits(), b.to_bits())`, `delay_row_idx`/`delay_rows` 비트, `env_row_idx`/`env_rows` 비트, `is_fifo_cell`, `all_fifo`를 결정론적 순서로 SHA-256 해싱한 64자 소문자 16진수다.
  - `generation: u64`: `from_expost` 시 `1`로 시작하며, 성공한 `rebuild_from_expost`마다 정확히 `+1` 증가한다.

## 2. 귀납 증명

1. **기저(`from_expost`)**: 입력 검증(`n > 0`, `n < u32::MAX`, `car_free` 유한 양수, `succ` 범위, `windows` 및 `bin_delays` 유한성)을 모두 통과한 단일 `G`에서 모든 파생 테이블을 로컬 변수로 생성한 뒤 `graph_digest`를 계산해 반환하므로, 초기 상태는 $\mathcal{I}_{\text{graph}}$를 만족한다.
2. **읽기 전용 조회(`&self`)**: 모든 조회 메서드(`solve_batch`, `solve_trip_with_hfree`, `replay_path`, `reverse_h_free_with_next`, getter)는 불변 참조 `&self`만 취하고 내부 가변성(`Cell`/`RefCell`/`Mutex`/unsafe)을 사용하지 않으므로 $\mathcal{I}_{\text{graph}}$와 `generation`을 보존한다.
3. **원자적 갱신(`rebuild_from_expost(&mut self, g: &ExPostGraph) -> Result<()>`)**:
   - 새 `next = Self::from_expost(g)?`를 완전히 구성해 검증한다.
   - `Err` 반환 시 `self`는 전혀 수정되지 않으므로 이전 $\mathcal{I}_{\text{graph}}$, `graph_digest`, `generation`이 그대로 유지된다.
   - `Ok` 반환 시에만 `next.generation = self.generation.checked_add(1)?` 후 `*self = next`로 단일 교체한다.
4. **동시 독자 격리**: Rust 소유권 규칙상 `&CertifiedTdspGraph`가 하나 이상 살아 있는 동안 `&mut self`가 존재할 수 없으며, 따라서 어떤 단일 독자(스레드 포함)도 하나의 조회 중 두 세대를 섞어 관측할 수 없다.

## 3. 파생 캐시 및 재시작 토큰 소유권

- **`ReverseHFree`**: 모든 필드를 비공개로 두고 `(graph_digest, target, dist, next)`를 결속한다. `solve_trip_with_hfree`는 `h.graph_digest == self.graph_digest && h.target == q.target`가 아니면 **즉시 `Err`를 반환**한다(기존의 무시 후 재계산 우회 제거).
- **`TripRestart`**: `graph_digest`를 포함하도록 확장한다(`input_digest`, `graph_digest`, `domain`, `start`, `target`, `offer_bits`, `interrupted`). `restart()`는 `self.input_digest == digest && self.graph_digest == graph.graph_digest()`, 인덱스 범위, `interrupted` 경계 유효성(`lower_s <= upper_s`)을 모두 검사한 뒤 재실행한다.
- **우회 경로 점검**: 공개 필드 대입, `ReverseHFree` 교차 사용, 교차 세대 `TripRestart`, `unsafe` 변이, 역직렬화 직접 생성 경로가 모두 차단된다.
