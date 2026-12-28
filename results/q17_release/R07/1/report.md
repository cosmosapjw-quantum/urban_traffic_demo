# R07 1 PASS

## 질문
여유 길이 상한 `B=max(0,S-O)`가 12셀 순환 흡수를 보장하는가?

## 결과
- `trap.md` 및 `escapes.tsv`에 `A ≤ B`, `P ⇒ 탈출 불능`(FIFO·고정회전·삭제/우회 부재 가정), `P_0 ⇒ P` 및 역 불성립(`H>0`), `p32` 개방 출구 반례를 증명·분리.
- Lean `r07_ph0_implies_p`, `r07_p_not_implies_ph0`, `r07_storage_upper_bound` 확인.

Q17-PARENTS B03@1@34d0d6b29498c499eb542e22a6d8b28dc35aa5887942a4dcb11499a6e15fa335,R03@1@855c412fe67dcc656e0412d408d246a22ddbd3e37c23e109d79fbefefa13470b
Q17-AUDIT a59aaacc0ebd956b7ff99994ed1c0851abea27c74422587b5a16381ad77d0059
Q17-FILES 5261a2306263375d92cbcf091d5d5e0cdbb90ba63dbce40f2f43ff5c7b77cab0
