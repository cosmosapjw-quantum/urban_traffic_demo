# B03 1 PASS

- `feeder_2160` 혼용차로 폐쇄 `[25200, 36000) s` (`s65_197` 셀 `3122, 3123`) 기준선을 정리했다. 무방어(`cycle_guard=off`)는 양 격자 `locked_end=11,102`, 대중교통 `4,813/30,020`; 기존 방어(`causal`)는 `locked_end=0`, `on_road_end=6`, `30,020/30,020`.
- `Q15 C05/2/transition.json`(`f4a7d72d...`) 관측 공백: `edges_coarse_40199`에 `11`개 간선만 존재(`113->589` 누락), `fine` 전환 직전/직후 간선 스냅샷 부재, `40201` 표본은 `40201.901065 s` 이후.
- 본 노드는 인과 증명이 아닌 기준선과 누락 간선 목록(`missing_edges.tsv`) 고정이다.
- 산출물: `traffic_baseline.json`, `missing_edges.tsv`, `J01.json`, `NODE.json`, `audit.tsv`.

Q16-PARENTS B00@1@d3347b4bc685b25ba0d1a048c18c086dc3b5b814ff2c6ad7982941a74d2301c5
Q16-AUDIT 941b089968fe81eaed9638cbbff5b3309e140f5be0a3072622c047b33ad6ca50
