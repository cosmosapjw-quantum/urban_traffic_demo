# 혼용차로 절의 출처와 적용 범위

본문은 선행 합성도시 혼용차로 폐쇄 실험의 결과를 해석한다. 이번 우회로 실험과 모집단이나 통행 건수를 합치지 않는다. 기존 결과와 독립 재집계 기록을 확인했으며 이 절의 원고 작성 중에 512개 분기를 새로 실행하지 않았다.

## 실험 정의와 재현 자료

배포 소스는 [v1.5.6](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/ec2c763fdfcb5a01564d390280cdef4154f508f6)이며 수치 자료의 기준은 [발행 후 기록](https://github.com/cosmosapjw-quantum/urban_traffic_demo/tree/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release)이다. 다음 링크는 해당 기록으로 고정했다.

| 본문에서 사용한 사실 | 대조한 자료 |
|---|---|
| 혼용차로 운행에서 도로 2구간 폐쇄, 경로 고정, 표적 고리, 승인 보류·해제 규칙 | [실험 설계](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/docs/qim/q17_release_20261228/CAUSAL_KO.md). 설계의 요구 사항과 실행 결과는 구별했다. |
| 운행 전반의 보류 규칙 적용·미적용 대조 | [운행표](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C09/5/service.tsv)의 mixed_closure 및 mixed_closure_legacy_off, [연장 결과](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C09/5/causal_rc.tsv)의 무개입 행. 미적용의 11,102는 도로 위 차량 수이고 고리 수는 1이다. |
| 12개 선두의 소요 길이와 목적 구간 여유, 기준 운행의 8개 진입과 시각 | [1.25초](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C07/5/coarse_domain.json), [0.625초](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C07/5/fine_domain.json)의 factual_40500_blocked_heads 및 decisions. 두 격자에서 12개 열의 값과 여덟 진입 시각이 같다. 본문의 숫자는 반올림했다. |
| 승인 전에 보류한 시각과 공간, 보류 종료 이후의 실제 이동 | [동일 조건에서 두 개입 순서 대조](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C07/5/paired.tsv). lawful_q17 두 격자에서 26702와 27132는 40194.94055087716초에 처음 보류됐다. 27132에 기록된 40358.015834708865초는 실통과 시각으로 썼다. |
| 선택별 교착과 예방, 극소성, 실제 보류 집합 | [1.25초 선택표](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C08/5/coarse_branches.tsv), [0.625초 선택표](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C08/5/fine_branches.tsv), [극소 집합](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C08/5/minima.tsv). 전원 통과 여부는 아래 독립 재집계를 우선했다. |
| 해제 시각 세 값에 대한 운행 결과 | [추가 운행](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/95219b1a7933b2f7f27f155a4e579f5413a86b05/results/q17_release/C09/5/causal_rc.tsv)의 34, 160 조합. 두 격자에서 각각 두 조합과 세 시각을 곱해 총 12회다. |

## 물리량 및 개입의 대응

고리의 첫 구간을 130으로 잡아 135, 136, 133, 115, 116, 166, 176, 151, 113, 589, 590을 거쳐 130으로 돌아온다. 본문 아홉째 열은 151에서 113으로 가려는 12 m 버스 31735이고, 열째 열은 113에서 589로 가려는 5 m 승용차 26702다. 최종 여유의 최솟값과 필요한 길이까지의 최소 차이는 서로 다른 양이다. 가장 작은 부족량은 마지막 경계의 5−4.214488950311292 m다. 장면에 나타난 9.592 m에서 4.592 m로의 변화는 과거 Q15 감사 §4의 측정치다. 이는 12 m 차량이 그 순간까지 진행하지 못한 최초 원인을 가려내기에 부족하다.

기준 운행에서 관측 순서로 6972, 26702, 15983, 6395, 28192, 27132, 6870, 26923을 0부터 7까지 번호 붙인다. α는 1번 26702의 149→113, β는 5번 27132의 153→113, γ는 7번 26923의 149→113이다. 선택한 번호 i에 대해 2의 i제곱을 더하면 {α,β}는 34, {β,γ}는 160, {β}는 32, {α,γ}는 130이 된다. 후자는 실제 발동이 2로 α만 보류되며 이때 종단 상태 해시가 α 단독과 같다. 규칙을 고정한 결과를 물리적 진입의 고정으로 바꿔 해석하지 않았다.

## 독립 재집계

- 2026-12-22의 MetroFlow_Q15_Local_Audit_20261222_KO.md §4와 2026-12-29의 MetroFlow_Q17_Local_Audit_20261229_KO.md §2를 함께 확인했다. SHA-256은 차례로 8b2b3c810068c81f283ad29fb54526d3b4f845b953f65bba5ec6249eee100d24, 6c313754df9588b76640770a234a9ffd818ead22ac5631b5148af76b3c9ecd21이다.
- MetroFlow_Q17_Audit_Evidence_20261229.zip에 보존된 Rust 독립 집계와 records/rawcheck.log의 결과를 대조했다. 로그의 SHA-256은 fdb8e583c7904449264705e3d2a67de0ff89b016f212307414364bf8dfd6b818이다. 격자별 (교착, 통과 대수) 집계는 (거짓,12) 96, (참,0) 67, (참,1) 93이다. heads_passed_40500은 512행 전부 참이어서 전원 통과 판정에 사용할 수 없다. 원자료와 대조하면 격자별 160행이 오판이었다. 통과와 도로 잔류 상한을 다시 적용해도 최종 예방 선택 조합은 바뀌지 않았다.
- records/prefix.log는 0, 34, 130, 160을 두 격자에서 재실행하여 전체 추적의 일치를 확인한 자료다. 모든 중간 경합에서의 승인 자격이나 모든 계산 오차를 증명하는 자료로 확대 해석하지 않는다. 본문의 두 동치식은 독립 계수와 극소해 완전 열거에 의존하는 유한집합 논증이다.
