# 최종 도시 producer 출력 요약 — 최종 C07 결합 판정 대기

원래 C05 campaign_v2의 세 도시 epoch_26에서 이미 저장된 scalar 값만 옮겼다. 새 prefix/all-epoch 검사, native scientific consumer, 물리 실행 또는 Python 과학 재계산은 수행하지 않았다. 이 표는 전체 Q04 PASS나 도시 수렴을 판정하지 않는다. 숫자는 원본 JSON의 native 숫자 token을 그대로 보존했다.

## 상태·성장

| 필드 | Valley | River | Coastal |
|---|---:|---:|---:|
| update index | 26 | 26 | 26 |
| native epoch | 29 | 29 | 29 |
| state epoch | 29 | 29 | 29 |
| P — receipt.population | 129309 | 129236 | 129123 |
| pending — receipt.pending | 0 | 0 | 0 |
| 누적 요청 — checkpoint.cumulative_requested | 26309 | 26236 | 26123 |
| 이번 성장 요청 — response.requested_growth | 1015 | 1010 | 1006 |
| 이번 배치 — growth.placed | 1015 | 1010 | 1006 |
| 마지막 성장 — checkpoint.previous_growth | 1015 | 1010 | 1006 |
| latent_rate | 0.1519926262379837 | 0.1514406018782415 | 0.4031579580586593 |
| state.requested_inmigrants | 29309 | 29236 | 29123 |

누적 요청 열은 checkpoint.cumulative_requested를 사용했다. 기존 state의 requested_inmigrants와 checkpoint.initial_requested_inmigrants=3000은 별도 장부로 JSON에 보존했으며 여기서 재합산하지 않았다.

## 마지막 날 native metrics

| 필드 | Valley | River | Coastal |
|---|---:|---:|---:|
| requested | 66120 | 66034 | 52912 |
| completed | 66120 | 66034 | 52911 |
| unfinished | 0 | 0 | 0 |
| stranded | 0 | 0 | 0 |
| unreachable | 0 | 0 | 1 |
| unsupported | 0 | 0 | 0 |
| service_requested | 19636 | 19537 | 39986 |
| work_requested | 39994 | 40039 | 12926 |
| road_vehicles_offered | 119558 | 121986 | 92456 |
| car_vehicles_offered | 102964 | 104258 | 78110 |
| road_wait_vehicle_s | 577856.7357589797 | 404416.62889842456 | 177869.48349603845 |
| source_hold_vehicle_s | 142172.90877638882 | 160117.3656536574 | 115579.42643314198 |

이 값들의 정확한 출처는 각 epoch_26/receipt.json의 /metrics다. 인구 P, purpose 요청, 차량 offer는 서로 다른 native 장부다. Coastal의 requested=52912, completed=52911, unreachable=1을 그대로 남겼으며 unfinished·stranded와 합치거나 수정하지 않았다. 대기 단위는 native 필드명대로 vehicle-s다.

## 비용의 시점 구분 — 단위 s

| 필드 | Valley | River | Coastal |
|---|---:|---:|---:|
| 당일26 SERVICE — receipt.metrics.service_cost_s | 568.9159124409479 | 649.8111233371291 | 624.3273664373063 |
| 당일26 WORK — receipt.metrics.work_cost_s | 569.4553293055668 | 640.3181697241628 | 643.2675372026821 |
| response26가 소비한 prior25 SERVICE | 572.0800210655123 | 650.961913155542 | 625.2374642668706 |
| response26가 소비한 prior25 WORK | 569.2380524115197 | 639.9573329524399 | 648.6138088937546 |

당일26 비용은 producer가 이미 산출한 receipt.metrics의 값이다. response26의 비용은 epoch26 입력을 만들 때 소비한 prior25 값이다. response의 native prior_source와 prior_checkpoint_dir 및 그 원본 checkpoint/day/access 파일의 실제 SHA를 JSON에 함께 보존했다.

## 기존 native 기억 진단

| 필드 | Valley | River | Coastal |
|---|---:|---:|---:|
| n_eff | 26 | 26 | 26 |
| total_epochs | 26 | 26 | 26 |
| alpha | 0.5 | 0.5 | 0.5 |
| initial_weight | 1.4901161193847656e-8 | 1.4901161193847656e-8 | 1.4901161193847656e-8 |
| initial_weight_upper | 1.4901161193847828e-8 | 1.4901161193847828e-8 | 1.4901161193847828e-8 |
| predeclared_26_observation_premise | true | true | true |
| status | Estimated | Estimated | Estimated |
| whole_city_convergence_claim | false | false | false |

위 값은 receipt.observed_rate_memory에서 직접 복사했다. observation_mask를 새로 세거나 기억계수를 재계산하지 않았다. service/work mask와 memory mask는 JSON의 source path·JSON pointer로 원본에 연결하고 배열 전체를 전개하지 않았다. Estimated와 whole_city_convergence_claim=false를 유지한다.

## 원본 파일 identity

모든 원본 경로와 실제 SHA-256은 FINAL_CITY_FIELDS.json의 source_files에 있다. 각 필드 그룹은 source_path와 source_json_pointer를 가진다. 아래는 표의 직접 출처이며, day와 prior25 입력의 전체 pin도 JSON에 포함된다.

| 도시 | 원본 경로 | SHA-256 |
|---|---|---|
| valley | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_26/checkpoint.json | ff54ee0d92c1a8f47054fc026f4333ccd0fee549d10edd5d00111c6a82901851 |
| valley | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_26/receipt.json | bc186249ffa0ff0f6caeb148a3dced8c26e739e0d7afc92d111f11b8c29967f2 |
| valley | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_26/response.json | afe077770564a418452a4f3597193b156fb128228fba18700be3d2366c1e4b91 |
| valley | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_26/state.json | 0a76f1aa727ae6848cf2cd1bf529a0b532ed3533c0e70760a5310150d4b79c2a |
| valley | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_26/growth.json | b496e09b65f9a8978ee909be671cab421a7eac5c847a500b77b9e65e97e06a20 |
| valley | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_26/day/day.json | efa88d1beb30abfa812a8cc9d527f71eec3181462528b470ea59bde72f416435 |
| river | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_river/epoch_26/checkpoint.json | 538d1e0419a8198a6589fdb58655516f7773821f05e05f4214336992fa7146f9 |
| river | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_river/epoch_26/receipt.json | 88bcc1570ee2d39df3e42e9e906be3402e3bf7abef65acc407c3b55c58cf3703 |
| river | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_river/epoch_26/response.json | 872d5f174667f94d64ae849d19f88f7d2b500b318f166863d27a610e6d11852f |
| river | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_river/epoch_26/state.json | f8800d53607109d386b71cb1c423bbc7b7b11bec2af03e59b649ddcc22aac156 |
| river | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_river/epoch_26/growth.json | 900ea90bcaac650fd8e3e4289575bf9e92136c5e79f80bd45f836940238af664 |
| river | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_river/epoch_26/day/day.json | 82a184d366cfcb2118891c1743051ea653d6e2897357d24f85056730c0caea77 |
| coastal | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_coastal/epoch_26/checkpoint.json | 2058ec7625a68fd9deb4ba3336a557f61b382e0f1bd3adb15ad4351644f19e83 |
| coastal | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_coastal/epoch_26/receipt.json | bc4c8fe4ff0e7cfd84fe22c312689b18349b90bdeeedae00258348d64b46de54 |
| coastal | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_coastal/epoch_26/response.json | 86822148c67d0ad71593bc059966087ce887e9930e6eaa0b2da0e8a23032129b |
| coastal | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_coastal/epoch_26/state.json | bc2049771b8210b02c2643e2a6d5fda1f3964625bc263372b0791d1c49b88ec2 |
| coastal | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_coastal/epoch_26/growth.json | f006234af22c6b98c47cd7d0947e2680d8a0d1c8d234c34c5916f6052578f996 |
| coastal | /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_coastal/epoch_26/day/day.json | 68ff7130e4ed60b0e0bd0bd1c8e7aa6654c8d30d254490d9e2657a0f67510b80 |

요약 JSON SHA-256: a07c450704fc48bc9d57bda1f6b67e91ffecedda6b2f52155d88cf260e741b4b

RESULTS_KO.md는 변경하지 않았다. 이 producer 요약을 최종 보고서에 결합하는 시점은 실제 C07 전체 conjunction과 필요한 최종 수용 결과가 확보된 뒤다.
