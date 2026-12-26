# R07 관측 시계와 재시작 및 출력 계약

## 1. 96프레임 공간 투영과 접기(fold) 동치

하루 지평 $H = 86,400\text{ s}$의 표준 관측 시계는 $T_{96} = \{900k \mid k = 1,\dots,96\}$ (`900, 1800, ..., 86400 s`)이며, 마지막 프레임 `t = 86400 s`는 제품 원장의 최종 `state_digests[-1]`과 동일 시각·동일 64자리 소문자 16진 SHA-256으로 결속된다. 구형 95프레임 자료는 별도 호환 경로에만 격리하고 신규 제품 승인(`q15_gate`)에 유입시키지 않는다.

1. **원셀 + 전용행(busrow) 단일 접기** (`qim_spatial.rs:355-475`):
   - 물리 링크 수 $N$, `transit_row_orig_cells == N`, `transit_row_parent_links`는 `[0, N)` 안의 엄격 증가 인덱스 배열(중복·역순·범위 밖 거부).
   - 각 원셀 $i \in [0, N)$ 및 각 전용행 $r = N+k$는 개별적으로 `mass, pending, entered, exited` 정수($\le 2^{53}-1$), `speed >= 0` 유한, 국소 보존식 `entered - exited == mass`, 이전 관측 대비 단조 증가(`entered >= prev.entered`, `exited >= prev.exited`)를 검증한다.
   - 부모 물리 링크 $p = \text{parent}[k]$로 정확히 한 번 접는다:
     $$m_{\text{sum}} = m_0 + m_b,\quad p_{\text{sum}} = p_0 + p_b,\quad e_{\text{sum}} = e_0 + e_b,\quad o_{\text{sum}} = o_0 + o_b$$
     (모두 checked integer add), $e_{\text{sum}} - o_{\text{sum}} = m_{\text{sum}}$, 점유 가중 평균 속도:
     $$v_{\text{fold}} = \begin{cases} (m_0 v_0 + m_b v_b)/m_{\text{sum}}, & m_{\text{sum}} > 0 \\ \max(v_0, v_b), & m_{\text{sum}} = 0. \end{cases}$$
   - `-0.0`은 `+0.0`으로 정규화한다. 정지 상태의 반복 `state_sha256`은 허용한다(시간은 반드시 엄격 증가 $t > t_0$).
2. **표시 집계 독립 재계산**:
   - `total_atoms = sum(row.0)`, `total_pending = sum(row.1)`, `max_atoms = max(row.0)`, `nonempty_links = count(row.0 > 0)`을 접은 행 배열에서 직접 산출한다.
   - 매 60초 정수 시각(`t % 60 == 0`)은 `series_per_minute[t] == (total_atoms, total_pending)`과 일치해야 한다.
   - **기존 결함 차단**: `v1.5.3` `metroflow-q10-product-integration --audit-frames`가 원본 `state_digests[i].sha256` 누락과 `max_atoms=888`, `nonempty_links=888`을 수용하던 문제(`B03 red-frame.json`)는 동일 출처의 두 표시 필드를 신뢰했기 때문이다. `C07`은 원본/표시 해시의 존재·64자리 16진 형식·일치 및 행 기반 전 항목 재유도를 필수화한다.

## 2. 정리 R07.1 (Dense + Delta 귀납 복원 동치)

프레임 시퀀스 $F_0, F_1, \dots, F_{K-1}$에 대해 $F_0$는 반드시 `Dense(R_0)`이고, 각 $k \ge 1$에서 `Dense(R_k)`이면 $\hat{R}_k = R_k$, `Delta(Δ_k)`이면 인덱스 범위 `[0, N)` 검사 및 중복 인덱스 거부 후 $\hat{R}_k[i] = \Delta_k[i]$ (존재 시), $\hat{R}_{k-1}[i]$ (미변경 시)로 정의하자.
- 귀납 기저: $k=0$에서 `Dense` 검증으로 $\hat{R}_0 = R_0$.
- 귀납 단계: $\hat{R}_{k-1} = R_{k-1}$이고 `changes(R_{k-1}, R_k)`가 정확히 `R_{k-1}[i] != R_k[i]`인 모든 쌍 $(i, R_k[i])$를 엄격 증가 순서로 포함하므로, 적용 결과 $\hat{R}_k = R_k$ (비트 단위 동일). □

## 3. 추가 감사 항목 계약 (`RESTART-TIME`, `TRIP-CSV`, `HTML`)

### 3.1 `RESTART-TIME` — 정리 R07.2 (관측 시계 서로소 분할)
요청 관측 시각 집합 $T \subset (0, H]$ (엄격 증가, 중복 0, 유한, 격자 `dt` 정수배), 체크포인트 시각 $c \in (0, H)$라 하자. $T$는 서로소 분할
$$T = T_{\le c} \sqcup T_{> c}, \quad T_{\le c} = T \cap (0, c], \quad T_{> c} = T \cap (c, H]$$
을 이룬다. 공통 초기 상태와 결정적 전진(`QIMSTAT4/5` 무손실 복원)에서:
- 저장 구간 `(0, c]` 실행은 $T_{\le c}$의 `state_digests`와 `save_receipt.json`을 기록하고 $t = c$에서 체크포인트를 저장한다.
- 재개 구간 `(c, H]` 실행은 `--prior-receipt`의 $T_{\le c}$ 관측(동일 `t = c` 포함 시 단 한 번만 유지, 이중 계상 금지)과 재개 구간 $T_{> c}$ 관측을 시간순으로 병합해 전체 $T$를 반환한다.
- **최소 반례 (`B03 replay-audit.json`)**: `T = {30, 90, 120}`, `c = 60`에서 `v1.5.3` 도구는 종료 해시(`1244ddee...`)는 동일했으나 `restart_digest_times = [120.0]`으로 `30, 90`을 유실했고, 경계 `T = {60, 120}`에서도 `[120.0]`만 남겼다.
- **판정 규칙**: 종료 해시 일치만으로 재개 성공을 인정하지 않는다. 지원하지 않는 조합은 캐시 조회 및 실행 **전에** 명시적 오류로 거부하고 성공 영수증을 만들지 않는다.

### 3.2 `TRIP-CSV` — 요청 출력 경로와 내용 정체성 분리
출력 내용 정체성(캐시 키)과 호출자가 지정한 외부 출력 경로(`METROFLOW_QIM_TRIP_TABLE`, `METROFLOW_QIM_TRIP_CAUSES`, `METROFLOW_QIM_MOVE_TRACE`)는 별개다.
- **최소 반례 (`B03 replay-audit.json`)**: 무출력 캐시 적중 시 새 `METROFLOW_QIM_TRIP_TABLE` 경로에 파일 미생성(`exists=False`), 반면 `--isolated` 새 실행은 `2,643,252` 바이트(`e00b00c5...`) 생성.
- **판정 규칙**: 캐시 적중 시에도 요청된 외부 출력 파일이 존재하지 않거나 내용이 비검증 상태면, 검증된 캐시 원자료에서 원자적(임시파일 + `fsync` + `os.replace`/rename)으로 생성하거나 독립 재실행한다. 헤더·ID·행·순서·SHA-256이 직접 생성본과 일치해야 하며, 쓰기 실패 시 성공(0)으로 반환하지 않는다.

### 3.3 `HTML` — 사전 조건 검사와 양 경로 렌더링
- **최소 반례 (`B03 replay-audit.json`)**: `--city` 없이 `--render-html` 요청 시 `rc=0`, `['day.json']`만 반환하고 HTML 미생성.
- **판정 규칙**: `--render-html`은 `--city` 존재를 캐시 조회·실행 **전에** 검사하고 누락 시 즉시 비-0 종료. 정상 도시 자료가 있으면 새 실행과 캐시 적중 모두 `spatial.json`, `temporal.json`, `view.html`을 검증·생성하고 최종 시각·표시 해시·프레임 수·무누락을 대조한다.

## 4. `B03` 근거 대조 (`audit.tsv` 연결)

|항목|입력|기대|B03 관측|판정|원자료|
|---|---|---|---|---|---|
|`RESTART-TIME`|`closure0`, `120 s`, `T={30,90,120}`, `c=60`|`[30.0, 90.0, 120.0]`|`[120.0]` (종료 SHA 동일)|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`TRIP-CSV`|무출력 캐시 + 새 `METROFLOW_QIM_TRIP_TABLE`|파일 생성 및 내용 일치|`hit_csv_exists=False` vs `isolated=2643252 B`|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`HTML`|`--render-html` (no `--city`)|실행 전 명시적 거부|`rc=0`, `['day.json']`만 반환|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|

## 5. 적용 한계와 구현 대응

- 288프레임 상한(`qim_spatial.rs:394`)은 표준 96프레임 일일 범위 밖의 무제한 메모리 팽창을 방지한다.
- 구현 대응: `C03` (`RESTART-TIME` 저장·재개 병합), `C07` (엄격 `qim_frame_audit.rs`, `HTML` 사전 검사, `TRIP-CSV`/`TRIP_CAUSES`/`MOVE_TRACE` 원자적 생성).
