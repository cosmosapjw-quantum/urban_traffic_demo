# v1.5.4 감사 표본

[사용 방법과 합격 기준](../REGRESSION_KO.md) · 원래 태그의 일회용 사본에서만 기준선 시험을 실행한다. 실데이터를 갱신하거나 저장소 테스트 경로에 이 파일들을 그대로 영구 추가하지 않는다. 가상 보조 입력의 경로를 사양에만 넣은 대조는 일반 검증 함수의 한계를 보인다. 후보 회귀 시험에서는 실제 통합 실행기의 사양 해석·입력 결속·읽기 경로를 함께 검사한다.

|자료|SHA-256|
|---|---|
|2026-12-27 감사 보고서|5e13a2051793fd3759c9917b88a248518b6419eb2e61b6a36d829713de9763f8|
|원본 증거 ZIP|c9690a0c9a9f245d6dc44ba0fe7da76c67dfa6d74ac9a836f7687c542e00eb2b|
|태그의 crates/metroflow-control/tests/q14_review.rs|347ed88029332b51960b5dae9e99a37f123b95ed109d67d2e9fe8368d267507f|
|extra.patch|804f3a96e4692ff1c82f45f5978635aa36412d245f7226d9f7b92c3a7b7fac13|
|q15_seal.rs|d0468b6405f3aaab39df8e06c52fd43869b0b9990d0eddc01105b18722195c5a|
|cities.rs|1d716ab0c4d7ead632b8ee1d602bb849fdc0c639a03f2a67ff59d9d3d82f1270|
|당시 로컬 run_c10_profile.py|4e890f591d876953721b3200440dcf2e77f026928ff59780c022a4b0614c7119|
|Q09 closure0.manifest.sparse.json|844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e|
|Q09 closure0.mm.json|089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff|

위 ZIP에서 재현에 필요한 세 파일만 원래 바이트로 가져왔다. 이 자료가 처음부터 저장소에 들어 있으므로 외부 ZIP을 내려받지 않아도 시험 구성을 시작할 수 있다. cities는 세 도시의 원본 해시를 비교한다. q15_seal의 c09_outputs는 C09 원본이 있어야 한다. Q15의 실행 폴더와 원시 입력이 다르면 보존본을 먼저 찾고 정확히 대응하지 않는 데이터에 과거 판정을 전이하지 않는다.

B01·B02에서 Q15가 계속 관리하는 원본 q14_review.rs도 단독 실행한다. extra.patch의 duplicate_digest, raw_balance, raw_fraction, missing_bins, missing_windows, unbounded_restart가 감사지점이다. sidecar_content_change는 별도의 음성 시험이다. 기존 프레임, 도시·재개 자료에서 성공한 대조를 삭제하지 않는다.
