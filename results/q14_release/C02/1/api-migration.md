# C02 API 변경 및 이행 안내 (`CertifiedTdspGraph`, `ReverseHFree`, `TripRestart`)

## 1. 소스 호환성 영향

- `CertifiedTdspGraph`의 모든 내부·파생 필드가 비공개(private)로 전환되었다. 외부 crate에서 직접 대입(`cg.closures[3].clear()`, `cg.all_fifo = ...` 등)하면 Rust 컴파일러가 `E0616` (field is private)으로 거부한다.
- `ReverseHFree`의 `dist`, `next` 필드가 비공개로 전환되고 `graph_digest`, `target`이 추가되었다.
- `TripRestart::capture`는 컴파일된 `&CertifiedTdspGraph` 참조를 필수 인수로 받아 `graph_digest`를 영구 결속한다.

## 2. 대체 호출법

| 구 호출 (v1.5.2) | 신 호출 (v1.5.3) |
|---|---|
| `cg.n_cells` | `cg.n_cells()` |
| `cg.all_fifo` | `cg.all_fifo()` |
| `cg.non_fifo_cell_count` | `cg.non_fifo_cell_count()` |
| `cg.is_fifo_cell` | `cg.is_fifo_cell()` |
| `cg.car_free` | `cg.car_free()` |
| `cg.min_free_s` | `cg.min_free_s()` |
| `&cg.closures[c]` | `cg.closures_for(c)` |
| `&cg.fwd_offsets` / `fwd_edges` / `rev_offsets` / `rev_edges` | `cg.fwd_offsets()` / `fwd_edges()` / `rev_offsets()` / `rev_edges()` |
| `cg.closures[3].clear()` (불법 변이) | `cg.rebuild_from_expost(&ex)?` (원자적 실패 안전 갱신, `generation += 1`) |
| `h.dist`, `h.next` | `h.dist()`, `h.next()`, `h.target()`, `h.graph_digest()` |
| `TripRestart::capture(digest, q, low, row)` | `TripRestart::capture(&cg, digest, q, low, row)` |

## 3. 실패·교차 세대 처리

- `rebuild_from_expost(&mut self, g)`는 새 세대를 완전히 구성·검증한 뒤 성공할 때만 `*self`를 교체한다. 실패 시 이전 `generation`, `graph_digest`, 모든 파생 테이블이 보존된다.
- `solve_trip_with_hfree`는 `h.graph_digest() != self.graph_digest()` 또는 `h.target() != q.target`이면 `Err`를 반환한다.
- `TripRestart::restart`는 `input_digest` 또는 `graph_digest` 불일치 시 `Err`를 반환하며, 동일한 세대에서는 기존 미결 경계를 재신뢰하지 않고 원 질의에서 재계산한다.
