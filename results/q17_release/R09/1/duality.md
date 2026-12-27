# R09 포함 극소 충분 원인과 예방 개입의 완전성

## 집합족 정의 (`U` 크기 `n = |U|`)
- `F = {D ⊆ U | Y(D) = 0}`: 40,500 s에서 `P`를 깨는 **선택** 마스크 전체(`fired_mask` 아님).
- `E ⊆ F`: `F` 중 40,500 s 12대 선두 통과, 86,400 s 대중교통 `30,020/30,020`, `locked_end=0`, `on_road_end<=6`, 108,000 s 전량 배출 및 보존 잔차 0을 입증한 분기 전체.
- 미관측(`?`) 또는 모순(`P=1 ∧ prevention_proved=1`) 금지. `F=∅ → NO_BREAK`, `E=∅ → NO_PREVENTION`, `Y(∅)=0 → FACTUAL_TRAP_ABSENT`.

## 정리: 전칭 충분성과 교차집합 쌍대성 (Lean `r09_iff_hitting_set`, `r09_deletion_witness_unhit`)
규칙 고정 집합 `K ⊆ U`에 대해 `∀ D ⊆ U \ K, Y(D) = 1`이 성립할 필요충분조건은 `∀ D ∈ F, K ∩ D ≠ ∅`이다.
- 포함 극소 충분성: `h_F(U \ K) = ∞`이면서 모든 `k ∈ K`에 대해 `D_k = h_F((U \ K) ∪ {k}) < ∞`가 존재해 `K ∩ D_k = {k}`이다.
- 비단조성 주의(Lean `r09_nonmonotone_breaking_and_sufficient`): `F={1,6}`(3비트)에서 `{1,6,7}` 기준 단일 비트 제거만으로 예방 극소성을 단정할 수 없으며 반드시 SOS DP `h(S) = min {D ∈ G | D ⊆ S}`로 `h(D) = D` 전체를 확인해야 한다(`O(n · 2^n)`).
- Q16 회귀 예시(기댓값 강제 금지!): Q16 표에서는 `breaking=prevention={34,160}`, `sufficient={32(size 1, 5=34), 130(size 2, 1=34,7=160)}`. Q17 합법 개입 표에서 `130`이 유지되거나 기각되어도 완전한 증인과 반례가 있으면 정당한 과학적 결과다.
- 문헌: Murakami & Uno (2014) hypergraph dualization, Reiter (1987) minimal hitting-set diagnosis.
