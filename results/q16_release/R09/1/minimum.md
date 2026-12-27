# R09 최소 충분 원인과 최소 예방 개입의 증명

- **정의**: 사실 궤적 $Y(\emptyset) = 1$ 아래:
  - $P$-파괴 개입족: $F = \{D \subseteq U \mid Y(D) = 0\}$
  - 실제 예방 개입족: $E = \{D \subseteq F \mid \text{prevention\_proved}(D) = 1\}$
  - 조건부 충분 원인 집합 $K \subseteq U$: $K$의 결정 규칙을 사실대로 유지할 때 나머지 어떤 마스크 $D \subseteq U \setminus K$에서도 $Y(D) = 1$인 집합.
- **정리 R09.1 (비단조 교차 쌍대성)**: 단조성 가정 없이 다음은 동치다:
  $$K\text{는 충분 원인} \iff \forall D \in F,\; K \cap D \neq \emptyset$$
  - **증명**: $(\Rightarrow)$ 어떤 $D \in F$가 $K \cap D = \emptyset$이면 $D \subseteq U \setminus K$이고 $Y(D)=0$이므로 충분성 반례다. $(\Leftarrow)$ $D \subseteq U \setminus K$이면 $K \cap D = \emptyset$이므로 $D \notin F$, 즉 $Y(D)=1$이다. (Lean 4: `r09_hitting_set_duality`, `r09_non_hitting_witness`)
- **정리 R09.2 (포함 극소성·전역 최소성·비단조 DP)**:
  - 포함 극소성: 각 $k \in K$마다 $K \cap D_k = \{k\}$인 증인 $D_k \in F$가 존재 (Lean 4: `r09_minimal_witness_breaks_reduced`).
  - 전역 최소성: $|K|$ 미만의 모든 후보 $K'$에 대해 $K' \cap D = \emptyset$인 반례 $D \in F$를 제시하거나 증명된 하한으로 배제.
  - 비단조 예제(`fixtures/example.tsv`, Lean 4: `r09_nonmonotone_example_witness`): `F={1, 6}`에서 $P$-파괴 최소 마스크 `[1]`, 실제 예방 `[6]`, 최소 충분 원인 `[3, 5]` (단일 제거로 전역 최소성 판정 불가).
  - SOS 상향 폐포 DP 불변식: $h(S)=1 \iff \exists D \subseteq S,\ D \in F$ (`b`번째 비트 처리 귀납, Lean 4: `r09_submask_counterexample_invariant`). 따라서 $K$ 충분 $\iff h(U \setminus K) = 0$.
- **복잡도·검산**: 표 DP는 시간 $O(n 2^n)$, 보조공간 $O(2^n)$ (분기 동역학 실행 비용 제외). $|U| \le 20$이면 `small_domain.rs` 독립 참조 도구와 완전 교차검산하며, $|U| > 20$이면 증명된 분기한정·미탐색 구간 체크포인트를 요구한다. 증명 없는 가지치기 금지.
- **동률·빈 해 규율**: 빈 $F$, 단일 해(`|K*|=1`), 동률 해(`|K*|>=2` 복수)를 정직하게 보고하며 특정 크기를 유도하기 위해 영역을 바꾸지 않는다.
