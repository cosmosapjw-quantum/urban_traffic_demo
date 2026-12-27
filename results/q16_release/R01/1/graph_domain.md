# R01 공개 그래프 정의역과 오류 전파

- **정의 (단위: 셀 수 무차원, 시간 s, 속도 m/s, 거리 m)**: `ExPostGraph`의 유효 정의역 $\mathcal{D}_G$는 다음 조건을 모두 충족한다:
  1. `n_cells > 0`
  2. `succ.len() == n_cells`, `car_free.len() == n_cells`, `windows.len() == n_cells`
  3. `bin_delays.len() == N_BINS (1440)`
  4. `v_car.is_finite() && v_car > 0.0` 및 모든 `c < n_cells`에 대해 `car_free[c].is_finite() && car_free[c] > 0.0`
  5. 모든 `u < n_cells`, `v ∈ succ[u]`에 대해 `(v as usize) < n_cells`
  6. 모든 `c < n_cells`, `(a, b, f) ∈ windows[c]`에 대해 `a, b, f` 유한 및 `a < b`
  7. 모든 `b < 1440`, `(&cell, &d) ∈ bin_delays[b]`에 대해 `(cell as usize) < n_cells` 및 `d.is_finite() && d >= 0.0`
- **가정**: 직접 구조체 생성 호출자는 공개 필드를 임의로 변이할 수 있으므로, `replay_path`는 사용 직전 `self.validate()?`를 호출한다.
- **정리 R01.1 (무-panic 오류 전파)**: 입력이 $\mathcal{D}_G$에 속하지 않거나 `path.is_empty()`, `t0` 비유한/음수, `start/target/path[i] >= n_cells`, `path[0] != start`, `path.last() != target`, `SimpleCell` 중복, 금지 회전, 중간/최종 비유한 시간이면 모든 슬라이스 인덱싱(`succ[w[0]]`, `windows[c]`, `bin_delays[bin]`) 전에 `Err`를 반환한다. (Lean 4: `r01_checked_indices_in_bounds`)
- **정리 R01.2 (원본–컴파일 귀납 동치)**: 유효 $G \in \mathcal{D}_G$와 합법 경로 $p = [c_0, \dots, c_k]$에 대해 길이 $k$에 대한 귀납법으로 `through(c, t)`가 `open_at → delay_at → +car_free → open_at` 연산 순서와 IEEE-754 반올림까지 동일하므로 양 경로의 도착 시각과 비용 $(t - t_0).max(0)$이 비트 동일하다.
- **최소 반례**: `missing_windows`(`windows=[]`), `missing_bins`(`bin_delays=[]`), `succ` 타깃 `>= n_cells`, `a >= b` 폐쇄창, `d = NaN/-1.0`.
- **복잡도 분리**: `ExPostGraph::validate`는 $O(|V|+|E|+W+D)$, `CertifiedTdspGraph::from_expost`는 1회 검증 후 불변이므로 경로별 조회는 $O(k \log w + k)$이다.
- **구현 대응·유효 범위**: `crates/metroflow-control/src/q10_theory.rs` (`ExPostGraph::validate`, `replay_path`), `q10_tdsp.rs` (`from_expost`). IEEE-754 `f64` 유한 시간 범위 한정.
