# R04 1 PASS

## 질문
동일한 캐시 키가 보장하는 결과 동치와 입력 교체 방지 조건은?

## 결과
- `identity.md` 및 `trip_rules.tsv`에 실행 전 스냅샷 고정 + 사후 해시 장벽(`INPUT_CHANGED`), `manifest+mm` 정적 `leg` 대조, `entered` 삼치 규칙(`UnsupportedNaN`/`PendingNaN`/`ObservedFinite`)을 정의.
- Lean `r04_trip_event_chain` 확인.

Q17-PARENTS R03@1@855c412fe67dcc656e0412d408d246a22ddbd3e37c23e109d79fbefefa13470b
Q17-AUDIT 95f688b3f050f8fee339fc76d7e2840fe7c6195114e404f96732c601a15991df
Q17-FILES e31158d26b5a99267c20d9eb575d7358ed4748eb383604d60db4c2d972645aba
