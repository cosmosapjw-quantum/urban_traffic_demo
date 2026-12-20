# R09 실행 비용과 오차 예산

## 1. 매개변수 및 최악 시간·메모리 분해

- $V$: 셀 수 (`feeder_2160` 5,438; 전용행 추가 시 약 6,000 내외)
- $E$: 허용 회전 간선 수
- $A$: 현재 도로 재적 차량이 남긴 활성 회전 수 ($A \le E$, 보통 $A \ll E$)
- $Q$: 경로 조회 수 (과거 코호트 `28,613`쌍 / `14`조건 = `400,582`쌍)
- $p$: 스레드 수 (`1` 또는 `8`, 제품 기준 `1`스레드, `wall <= 7,200 s`, `RSS <= 8 GiB`, `AS <= 8 GiB`)

| 구성 요소 | 시간 복잡도 | 추가 메모리 | 비고 |
|---|---|---|---|
| `CertifiedTdspGraph` 생성 + `graph_digest` | $O(V + E + 1440 V_d + W \log W)$ | $O(V + E + 1440 V_d)$ | $V_d$: 지연 보유 셀 수; 해시 1회 추가 `~1 ms` |
| `rebuild_from_expost` | 동일 | **일시적 2세대 공존** ($2\times$) | 실패 시 기존 세대 즉시 유지 |
| FIFO Dijkstra (`all_fifo == true`) | $O((V + E) \log V)$ / 질의 | $O(V)$ 스레드별 `TdspScratch` | `ReverseHFree` 공유 시 `(digest, target)` 검증 $O(1)$ |
| 비FIFO 레이블 탐색 | 최악 지수적 → 예산 제한(`max_expansions`, `max_frontier`, `max_time_ms`) | $O(\text{max\_frontier})$ | 미결 폭 `[L, U]` 정직 반환 |
| `CycleGuard::Causal` (`ActiveTurns` + 국소 `SCC(j)`) | 평상시 $O(1)$ 필터; 발동 시만 $O(|V_S| \cdot |E_S|)$ (Bellman-Ford, `SCC(j)` 제한) | $O(E + V)$ | $E'_{\text{int}}[j] < 12$이고 active in/out $\ge 1$일 때만 발동; 누락 반례 시 완전 SCC $O(V+A)$ 기준 |
| 추가 96번째 공간 프레임 1회 | $O(V)$ 직렬화 + delta | 프레임당 수백 KB(`spatial.json` 증가 `< 1 MB`) | 96회 누적 메모리 상수(`O(V)`) |
| `v1_move_trace.rs` 추적 | $O(1)$ 청크 해싱 | $O(\text{chunks} + \text{cap})$, `cap <= 4096` | 상태 바이트 무변경 |

## 2. 정밀도 및 비트 동일성 규칙

- `R02` 폐쇄/통과 연산 및 `R05` 정수 여유 연산은 재배열·`fast-math`·근사 수평합 금지.
- 병렬/벡터 최적화는 반드시 기준 구현 대비 **상태 해시 비트 동일성** 확인 후에만 채택한다.

## 3. `C10` 벤치마크 및 자원 예산 계약

- **제품 통합(`C09`)**: `wall <= 7,200 s`, `peak RSS <= 8 GiB`, `address space <= 8 GiB`, `1` vs `8`스레드 및 `43,200 s` 재시작 비트 동일.
- **성능 전용 `ABBAAB` + `6P` (`C10`)**: `coarse`(`connected`) 및 `fine`(`fine-standard`) 양 격자에서 `idle_fraction >= 0.75`인 유휴 머신 슬롯으로 측정. 후보/최종 슬롯 `wall < 600 s`, `RSS < 4 GiB`. **물리 개입 전후 속도(`cycle_guard=off` vs `causal`)와 동일 물리 구현 가속을 분리 보고**한다.
