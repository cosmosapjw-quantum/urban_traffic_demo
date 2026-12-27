# B02 1 PASS

## 질문
재봉인된 캐시·원장·계측 요약에서 손상된 값을 `v1.5.5`가 식별할 수 있는가?

## 방법 및 관측
- **D04**: `120 s` 도시 표본에서 표시 해시 단독 변조는 `rc=2`로 거부됐으나, 원본·표시 동시 `0^64` 치환·빈 `temporal.json`·bin 삭제 재봉인은 모두 `rc=0 reused=true`로 오승인됨.
- **D05**: `Q09 26,400 s`(`30,297`행, `3,507 = 1,671 + 109 + 1,663 + 64`)에서 차량 45의 `entered` 음수(`-1`), 차량 0의 `leg` 변조(`0→9`), 완료 차량 45의 `entered=NaN` 재봉인이 모두 `rc=0 reused=true`로 반출됨.
- **D06**: 빈 도로 `diamond9`의 가짜 순환 `[[0,0]]`, `Q09` 첫 관측 `ledger[0][0]=999999`, `totals` 길이 2/값 변조, `replica_scale=65`, `replica=1` 실행에 대한 `replica_scale=2` 표기가 모두 `qim-ledger`에서 `rc=0` 통과(`qim-run` 자체는 `r=0, 65` 거부). `completed[0]` 1 감소는 단독 잔차 0이므로 여정 교차검증 필요 확인. 중간 시점(`t=100,200,300 s`) 실측 결과 `r=1: 4+2=6 (on_road=5, mass=5)`, `r=2: 7+2=9 (on_road=8, mass=8)`, `r=64: 228+2=230 (on_road=229, mass=229)`으로 현재 엔진은 `queue.len()`(원자 수=차량 수) 단위로 기록하고 승용차 수요만 `r`배(버스는 2대 고정)임을 규명.
- **D07**: Q16 C10 원시 시도 `16`개(coarse `7/7`, fine `7/9`, 폐기 `2`) 재집계 성공. 빈 `state_digests_sha`(`parity=true`), `binary_sha256="X"`, `B→A` 재표기, `--partial` B군 삭제가 모두 `rc=0` 통과.

## 잔여 한계 및 다음 행동
- `R03`–`R06`에서 보존식·입력 고정·외부 관측 앵커·계측 식별성을 정식화하고 `C03`–`C06`에서 Rust로 교정한다.

Q17-PARENTS B00@1@49b54c50e65463f37b0c01b07dc1050817e1ade64bc37e4d9f5e2d813cea488d
Q17-AUDIT df8c04a184d1bce7308b67af25c83bf8be9d9711a5067be7c4b7596382178f8a
Q17-FILES fda0a212fc8441da0ccfdf80ca4414163d6f101be3494536b114f4e140c94929
