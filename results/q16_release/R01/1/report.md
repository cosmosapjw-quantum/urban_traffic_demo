# R01 1 PASS

- `ExPostGraph` 정의역 $\mathcal{D}_G$와 7개 무-panic 선행 검사 조건, `through` 길이 귀납 동치, 컴파일($O(|V|+|E|+W+D)$) vs 경로별($O(k \log w + k)$) 비용 분리를 증명했다.
- Lean 4: `MetroflowQimQ16.r01_checked_indices_in_bounds` (`0 sorry`). 구현 대응: `q10_theory.rs`, `q10_tdsp.rs`.

Q16-PARENTS B01@1@fb647efc6b2fc8fa5664eac1fb8dc71a4eda41ad3dd3ec30a53fcbf779950225
Q16-AUDIT ca034372ffdff63df691b6f64dec8613fc0bbba6f054d6418a21dc6cdc664d30
