# R01 승인 증거의 닫힘과 참조 무결성

## 정의 및 가정
- 외부 고정 루트 `r_ext`는 검증 대상 저장소 외부 CLI 인자 또는 검토된 Git 객체 SHA-256으로 주어진다.
- 닫힘 그래프 `G = (V, E)`에서 루트 `r_ext`는 `approval.json` → `candidate.sha256` → 활성 `events.tsv` → `{ID}/{att}/report.md` (`Q17-PARENTS`, `Q17-AUDIT`, `Q17-FILES`) → `audit.tsv` / `files.tsv` → 각 `{ISSUE}.json` → `artifacts[]` 및 실파일 잎(`mutations.tsv`, `installed.sha256`, `package_tree.tsv`, `branches.tsv`, `minimum.json`)으로 이어지는 유한 DAG이다.
- 각 간선은 정규 파일(비 심볼릭 링크), 정규 상대경로(경로 이탈·중복 금지), 바이트 길이 및 SHA-256 일치 조건을 만족한다.

## 정리 및 유도
1. **구조 닫힘 vs 의미 승인 분리(Lean `r01_hash_closure_does_not_imply_semantic_pass`)**: `hashOk ∧ semOk`에서 어느 한 잎의 의미 술어 `semOk = false`이면 전체 승인도 `false`다. 따라서 `V02/2/mutations.tsv`의 36행 `PASS → FAIL` 변이는 바이트 해시를 재봉인해도 `MUTATION_FAILED`로 거부된다.
2. **귀납 닫힘**: 깊이 0(`r_ext`)가 신뢰 가능하고 모든 내부 노드의 모든 자식 해시가 일치하며 각 잎이 의미 술어를 만족하면, 유한 DAG 전체에서 미승인 변경·누락·삽입·재명명·내부 전체 재봉인(`D01_N11`)이 배제된다.
3. **판정 사유 정합성(Lean `r01_reason_mismatch_rejected`)**: 부정 시험 판정은 `(code, stage, field, rc, side_effect=0)`의 완전 일치만 수용한다. 선행 시간 오류(`DIGEST_TIMES`)가 후행 원장 오류(`COMPLETED_GT_EXITED`)를 가리면 `REASON_MISMATCH`다.

## 최소 반례 및 복잡도
- 자기 참조 반례: `candidate.sha256`가 자신을 해시하거나 `approval.json`이 자신의 `report.md` SHA를 포함하면 순환 의존으로 비결정.
- 내부 전체 재봉인 반례(`D01_N11`): 묶음 내부 해시를 일관되게 재생성해도 외부 `r_ext` 불일치로 거부(`EVIDENCE_ROOT`).
- 복잡도: `O(|V| + |E| + B)` (`B`는 총 참조 파일 바이트).

## 구현 대응 및 한계
- `C01` (`q17_error.rs`, `q17_gate.rs`, `metroflow-q17-release-gate`).
- 한계: `r_ext` 자체의 외부 보관 무결성은 로컬 실행 환경·Git 원격의 신뢰 경계에 의존한다(보안 서명·악의적 위변조 방어는 범위 밖).
- 문헌: in-toto (Torres-Arias et al., 2019), Barr et al. (2015) test oracle; `cosmo-wiki` BM25 결과는 보조 참고로만 사용.
