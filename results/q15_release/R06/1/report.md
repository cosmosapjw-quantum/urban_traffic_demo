# R06 1 PASS

## 판정

- 질문과 범위: `closure0` 외향 통행(`n = 28,613`)과 첨두 폐쇄 노출 집단(`n = 8,433`)에서 정보 지연(`60 s`) 인과성, 일일 절단 도로 비용 vs 미검열 무한 상한, 개별/집단 후회비용 구간, 엄격한 `U_cand < L_ctrl` 승격 기준을 정리·증명했다.
- 핵심 결과: 정리 R06.1(후회비용 `[next_down(max(0, c_lo - U*)), next_up(max(0, c_hi - L*))]`, 차이 구간 `[L_cand - U_ctrl, U_cand - L_ctrl]`, 탐색 불확실성 구간과 통계 CI의 구별), `enroute_switches == 0` 승격 금지, 동일 출발 고정 비교와 전체 정책 효과 분리.
- 기준선 해석(`B02`): `spillback_enroute_on`은 주행 중 변경 `0`건으로 효용 주장 불가(`2442/28613` 미결), `uncontrolled_q08_enroute_on`(`30,929`회 변경, `[5600.820, 5675.561]`)은 `fixed`(`4688.338..4725.345`) 대비 확실한 악화.
- 한계: 탐색 미결 폭이 큰 경우 `Inconclusive`는 예산 증대 재인증(`C04`)으로 해소해야 하며 정책 실패로 단정하지 않는다. 다음 준비 노드: `R09`(`R07,R08` 완료 후).

## 재현

- 산출물: `results/q15_release/R06/1/policy.md` (SHA-256 `a21ace69570abe9c4d0dd00eb9079a8fda8dbf79814e5ed9696a1310aff63976`)
- 구현 대응: `C08`(`v1_qim_adaptive_route.rs`, `switches.tsv`, `policy.json`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|R05|1|a0ee2f74d39392083e21886debb5d05069438c8129879838c380ccc9bf71d62b|service.md (R05 1 PASS)|
