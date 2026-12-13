# Q08 SHAPE 형태학 LOTO 진단 및 UGD-1 차단 결정

- **거버넌스 상태**: `BLOCKED_ON_UGD_1` (`BLK-T1-01`). Rule 8 생성기 정본(`atlas_fabric.rs`, `atlas_grow.rs`) 해시 불변 확인.
- **LOTO 범위**: 5개 도시군 109개 도시 × 2개 시드(`11, 12`) = **218회** 평가 (`7a203fc2` 생성 실패 3건, 철회된 `18ff0987` 실패 1건).
- **미해결 결함**:
1. `both` 기준 `blocks_per_km2` 중앙값 비는 **1.403x–2.313x**(`compact` 1.403x ~ `estates` 2.313x)로 0.85–1.25 목표를 초과.
2. `gridiron` 블록 세장비(`block_elongation`) 생성/실측 분산 비는 `7a203fc2`에서 **1.981** (실패). 철회된 `18ff0987`은 `gridiron`을 1.758으로 낮췄으나 `compact` 쌍대 log-W1 비를 1.137(95% CI [1.015, 1.184])로 악화시켜 철회됨.
- **차단 사유**: `block_size` Rule 8 슬롯 소진(0/2) 및 `block_shape` 잔여 슬롯(1/2) 사용 범위(`UGD-1` 옵션 A/B/C)에 대한 인간 승인 전까지 생성기 수정을 금지한다.
