# R07 관측 시계와 최종 상태의 일치

## 1. 관측 시계 정의

24시간 연속 실행($T = 86,400\text{ s}$)의 관측 시계를 다음과 같이 정의한다:
$$t_k = 900k\text{ s}, \quad k = 1, 2, \dots, 96 \quad (900\text{ s} \le t_k \le 86,400\text{ s}).$$

## 2. 단일 읽기 전용 관측 순서 및 무간섭 증명

`v1_qim_engine.rs`의 3개 상태 digest 생성 지점(중간 체크포인트 $0 < c < T$, 연속 종료 시점 $T$, `--resume` 종료 시점 $T$)이 모두 **동일한 읽기 전용 함수** `observe_state_digest(&q, &bytes, &final_sha)`를 호출한다.

실행 순서 계약:
1. 물리 전진: `q.advance(t_k, &mut wall)?`
2. 불변식 검증: `q.check()?` (종료 시점에는 추가로 `verify_transit_row_isolation(&q, orig_cells_trow)?`)
3. 정규 직렬화: `let bytes = q.encode(); let sha = sha256_hex(&bytes);`
4. 읽기 전용 관측: `observe_state_digest`가 불변 참조 `&q.road_state`에서 `cells` (`mass`, `entered`, `exited`, `speed`, `pending`), `totals`, `ledger`, `jam_census`, `stuck_census`를 직렬화하고 `(time_s, state_bytes, sha256)`에 결속한다.

**명제 (관측 무간섭)**:
`observe_state_digest`는 `&QimEngine` 및 `&[u8]` 불변 참조만 받고 전역/난수/시계 상태를 읽거나 변경하지 않는다. 따라서 관측 ON/OFF에서:
- 물리 전진 step 수 및 사건 순서가 동일하며,
- 난수 소비가 동일하고,
- `q.encode()` 바이트와 `sha256`이 비트 단위로 동일하다.

## 3. 중복 제거 및 실행 모드 구분

- **중복 요청 방지**: `checkpoints` 목록을 필터(`c > 0. && c < end_s`) 및 정렬·중복 제거하여 $T$가 중간 루프와 종료 블록에 이중 기록되지 않게 보장한다(최종 $T$ 관측은 정확히 1회).
- **연속 실행 vs `--resume`**:
  - 연속 실행(96개 체크포인트 요청): `state_digests` 96개 전원 `cells`/`totals`/`ledger` 포함, `qim_spatial` 출력 `frames.len() == 96`, `unobserved_digest_times_s == []`.
  - `--resume` 실행: 체크포인트 이후 최종 1개 digest만 생성하되, 동일한 `observe_state_digest`로 `cells`/`totals`/`ledger`를 포함해 종료 상태 투영 가능성을 보장한다.
- **금지 사항**: `85,500 s` 복제, 추가 물리 step, 가상 보간, `unobserved_digest_times_s` 표시만 지우는 우회 모두 금지한다.
