# R03 1 PASS

## 질문
복제 단위와 관측 시점에 따라 어떤 보존식이 성립하며, 무엇이 단독 잔차로 숨겨지는가?

## 결과
- `units.md`에 `B02` 실측(`r=1:5, r=2:8, r=64:229` 원자=차량)에 근거한 차원표 및 이중 배율 배제 규칙 정리.
- `conservation.md`에 전 시각 `ledger`/`totals` 검증, `CYCLE_ON_EMPTY_ROAD` 우선 검사, `post_exit` 잔차 은폐 반례(`D06_N06`) 증명 및 Lean 3개 정리 확인.

Q17-PARENTS B02@1@00e07881481cf1250717f338162128aba7e8fb6d55f75001c6cef66482ca79ba
Q17-AUDIT fbb21f00c038ede7f25f080910d06e5496fcd4da670edf3f3f45064f96660f33
Q17-FILES 012182ab1c05a594d01a11615f1f0943fa68ad8878e6f44b390d2089f7212efe
