# R09 실행 비용과 결정성의 경계

## 1. 복잡도 및 메모리 분해

셀 $V$, 허용 회전 $E$, 활성 대기 간선 $A$, 실제 탐색 확장 수 $X$, 프런티어 상한 $F$, 스레드 $p$, 관측 링크 $N$에 대해:

|단계|시간 복잡도|작업 공간(메모리)|결정성 조건|
|---|---|---|---|
|지속 대기 순환 검사(Tarjan SCC)|$O(V + A)$|$O(V)$|고정 셀 인덱스 순서|
|96프레임 순차 공간 감사(`qim_frame_audit`)|$O(96 N)$|$O(N)$|정수 합산 및 행 순서 불변|
|고속 경로 `all_fifo` / 단일 라벨 Dijkstra|$O((V + E) \log V)$|$O(V)$|`(t_bits, cell_id)` 최소 힙|
|비FIFO `SimpleCell` 탐색|$O(X \cdot d_{\max})$ (최악 지수 가능; 조건부 상계만 사용)|$O(X + F \cdot 32\text{ B} + V \cdot 24\text{ B})$|`trip_id` 정렬 병합|
|`Walk` 유계 탐색|$O(|S_{\text{walk}}| \cdot d_{\max})$|$O(|S_{\text{walk}}|)$|동일 비트 중복 제거|
|`ReverseHFree` 및 `entry_potential`|$O((V+E) \log V)$|$O(V)$|목적지 정렬 그룹 처리|
|2단계 원장 보존식 검증(`R08:3`)|$O(K + |T|)$ (`K=3` 모드)|$O(|T|)$|checked `u128` 정수 연산|

- `r07_route_scratch_bytes_per_thread(n_cells, max_frontier) = 24*n_cells + 32*max_frontier`.
- `p = 1` vs `p = 8` 결정성: 스레드별 독립 scratch + 목적지 정렬 그룹 + `trip_id` 오름차순 병합.

## 2. 실행 예산 및 자원 한계

- 도시 시뮬레이션(100,000명, 86,400 s): 실행별 `wall <= 7200 s`, 최대 RSS 및 주소공간 각각 `<= 8 GiB`.
- 성능 비교 슬롯(두 격자, 단일 스레드 `ABBAAB + 6P`): `wall < 600 s`, `RSS < 4 GiB`, 유효 표본 `idle >= 0.75`.
- 스토리지 가드레일: 대형 배치 전 `df -B1 /`와 `git research admit` 확인 (`/` 150 GB 하한; 빌드·대용량 출력·백업은 `$TMP_SHM` 및 `$EXT_BACKUP`으로 라우팅).

## 3. 캐시 vs 신규 계산 비용 분리

성능 가속 주장은 반드시 실제 신규 계산(`--isolated` 또는 빈 캐시) 기준으로만 측정한다. `fresh`, `hit`(원자료 스트리밍 SHA-256 + `R(req)` + Rust 2단계 원장 재집계), `repair`, `emit`(원자적 외부 출력 생성), 동시 실행 락 경합을 각각 분리 계측한다.
