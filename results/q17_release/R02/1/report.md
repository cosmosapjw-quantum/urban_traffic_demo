# R02 1 PASS

## 질문
반사실 증서가 생성기 결론을 신뢰하지 않고 원자료로 돌아가는 완전한 검증 조건은?

## 결과
- `certificate.md` 및 `obligations.tsv`에 15개 `D02` 음성 의무와 우선순위(`TRACE_EMPTY` → `BOUNDARY_UNRESOLVED` → `TRACE_END_MISSING` → `RING_INCOMPLETE` → `EVENT_ORDER` → 내용 검증)를 정의.
- Lean 4.36.0 `r02_empty_trace_precedes_ambiguous_boundary`, `r02_contradiction_rejected` 확인.

Q17-PARENTS R01@1@b84a1fb3fc521ad6bbb763e5c24f9823b04281e76f4b81dce776353a8fc5ac2c,B03@1@34d0d6b29498c499eb542e22a6d8b28dc35aa5887942a4dcb11499a6e15fa335
Q17-AUDIT 1cd41b13026d073a215621c1dba42bd2f509178ba2aafa8e306d35f7b98aa723
Q17-FILES acb3c4820c828bea717e0a675ca727ee2ddb837bb07ecf3a53793ffefe5381b0
