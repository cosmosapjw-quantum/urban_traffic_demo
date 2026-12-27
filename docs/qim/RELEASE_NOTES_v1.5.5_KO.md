# MetroFlow v1.5.5

`v1.5.4`(`0486d21fcf94148e279e7f0398934113624830c7`, 태그 객체 `19fe467adc19e0c7086094fd0fd80ac5d59f5669`) 독립 감사에서 확인된 추가 결함 8건(`A01`–`A08`)과 이중 격자(`1.25 s` coarse / `0.625 s` fine) 혼용차로 교착의 최소 공동 원인·개입 증명 문제(`J01`)를 해결하고, `B00–B03 → R01–R10 → C01–C10 → V01–V03`을 완수했다. 과거 `v1.5.4`·`v1.5.3`·`Q15`·`Q14`·`Q13`·`Q10`·`Q09` 승인 기록, `PLAN_1_5_4.json`(`a2e37db2...`), `MetroflowQim.lean`, `tests/q13_budget.rs`, `tests/q14_review.rs`는 바이트 단위로 보존했다.

## 1. 해결된 `v1.5.4` 감사 결함 8건 (`A01`–`A08`, 순수 Rust 백엔드 / Python 프런트엔드)

- **`A01` (보조 입력 `mm` 결속 누락)**: `required_spec_sidecars`·`write_driver_seal`·`verify_driver_seal`이 모든 `mm=` 보조 입력의 길이와 SHA-256을 강제 결속하고 빈 값·중복 충돌을 거부한다. 과거 `mm` 해시가 누락되었던 `8`개 실행 확인서를 모두 `mm` 바인딩으로 재검증·재계산했다(`prior_8_recomputed_with_mm_count=8`).
- **`A02` (상한 미확정 경로 탐색 직렬화·재시작)**: `WireBound`(`Finite`, `UnboundedUpper`, `Unreachable`, `ArithFailure`) 4개 상호 배타 태그와 `TripRestart` v3(`metroflow.trip_restart.v3`)를 도입해 `-0.0 → +0.0` 정규화, `null` 차단, `query_seal` 결속, v2 유한 호환, 메모리·파일 재개 일치를 검증했다.
- **`A03` (Rust 직접 CLI HTML 없는 성공)**: `--city` 누락 및 미지원 단일 호출 `--render-html` 캐시 미스를 사전 거부(`rc=2`, `entries/` 오염 `0`)하고, `--pending-html` → 프런트엔드 렌더링 → `--html-file` 2단계 원자적 게시 및 캐시 적중 재검사를 구현했다.
- **`A04` (공간 프레임 원본 중복·원시 셀 보존)**: `qim_frame_audit.rs`에서 `96 == 96` 일대일 대응, 소문자 64-hex 원본·표시 해시 일치, 전용 행 병합 전 원시 셀 정수 보존(`entered - exited == mass`) 및 프레임 간 단조성을 강제한다. 기본·전용 통합 두 화면 모두 `96/96` 통과.
- **`A05` (중복 JSON 키·불완전 이동표 재승인)**: `StrictVisitor`로 중첩·배열·`\uXXXX` 이스케이프 중복 키, 비유한 실수, 후행 바이트를 거부하고, `validate_trip_table_csv`가 절단·삭제·중복·순열·범위 오류·`trips_created=0` 위조를 차단한다. 활성 `26,400 s` `TRIP-CSV`(`30,297`행) 새 실행/적중 바이트 일치(`f3852f1f...`).
- **`A06` (공개 그래프 API panic)**: `ExPostGraph::validate()`가 차원, `v_car`/`car_free`, `total_turns`, `succ`, 폐쇄 구간, `bin_delays`를 인덱싱 전에 검사해 손상 입력을 panic 없이 `Err`로 반환한다.
- **`A07` (차량군·셀 재고·보존식 검증 공백)**: `validate_day_receipt`가 `replica_scale >= 1`, `vehicles.modes == ["car","freight","bus"]`, `cells.{mass,pending,entered,exited,speed}`, 완전한 `stuck_census`(빈 `{}` 거부), `u128` 2단계 보존식을 검증한다. 활성 `26,400 s` 표본: `3,507 = 1,671 + 109 + 1,663 + 64` (`residual=0`).
- **`A08` (성능 프로파일러 Rust 이전)**: `metroflow-q16-perf`(`q16_perf.rs`)가 `/proc/stat` `cols[0..8]` 합산으로 `guest`/`guest_nice` 이중 계상을 제거(`155/180` vs 구 `0.775`), 정숙 호스트 스케줄링·표본 채택·폐기·중앙값·비율·상태 동치·재집계를 순수 Rust로 수행한다(`python_used=false`, Python 과학 라이브러리 임포트 `0`, `PATH=/nonexistent` selftest 통과).

## 2. 혼용차로 교착 이중 격자 최소 원인·개입 증명 (`J01`)

`1.25 s`(coarse) 및 `0.625 s`(fine) 양 격자에서 12셀 순환(`130→135→136→133→115→116→166→176→151→113→589→590→130`, 누락되었던 `113→589` 포함) `86` 스냅샷 × `12` 간선 = `1,032`행씩 총 `2,064`행을 복원하고 즉시 가용 공간 `A = max(0, S-O-R-H)`와 상한 `B = max(0, S-O)`를 구분했다.

- **전환 시각(양 격자 동일)**: `first_p_b = 40199.773282028014 s`(`road_move`, seq 51 post), `first_p_h0 = 40201.901065110374 s`(`hole_mature`, seq 56 post).
- **완전 탐색 결과(`|U|=8`, `2^8 = 256` 합법 `HoldUntil(40205.91841669115 s)` 분기, 미탐색 `0`)**:
  - 양 격자 모두 `Y(D)=0 ⇔ prevention_proved(D)=1 ⇔ (u5 ∈ D) ∧ ((u1 ∈ D) ∨ (u7 ∈ D))` (`0/256` 불일치, `|F|=|E|=96`, `96/96`이 `30,020/30,020` 완료·`locked_end=0`·`on_road_end<=6`·배출 `0` 통과).
  - 최소 교착 파괴 개입(`min_breaking_masks`) = 최소 예방 개입(`min_preventing_masks`) = **`[34, 160]`** (크기 `2`).
  - 최소 충분 원인 히팅셋(`min_sufficient_masks`) = **`[32]`** (`{u5 = 27132, 153→113}`, 크기 `1`).
  - **가설 철회 공시**: 사전 다중 원인 가설(`|K| >= 2`)은 기각되었다(`multi_cause_hypothesis_supported=false`). 기본 런타임에서 관찰자·`HoldUntil`은 비활성이다.

## 3. 서비스·정책·성능 및 비승격 기능

- **혼용차로 폐쇄 서비스(`service.tsv`)**: 기본 `CycleGuard::Causal` 하에서 `coarse`(`30,020/30,020`, `locked_end=0`, `on_road_end=6`, `108,000 s` 배출 잔여 `0`, `d2d_mean=6,564.942 s`, `p95=17,032.804 s`, `max_wait=21,347.413 s`, `cg_holds=38,943`)와 `fine`(`30,020/30,020`, `locked_end=0`, `on_road_end=6`, 배출 `0`, `d2d_mean=6,570.209 s`, `p95=17,023.017 s`, `max_wait=21,344.913 s`, `cg_holds=103,586`) 모두 Q15 대비 악화 없음(`mixed_closure_legacy_off`는 `locked_end=11,102`, 대중교통 완료 `4,813`).
- **비승격 opt-in 기능**: `bus_detour` 및 `route_spillback=causal_upstream`은 부작용으로 인해 기본값에 승격하지 않았다(`opt_in_features_kept_non_default=true`).
- **`C10/4` 순수 Rust 정숙 호스트 `ABBAAB+6P` (`A`=`v1.5.4` `6e99f69a...`, `B`/`P`=`v1.5.5` `569999c5...`, 병렬·SIMD 미채택; 원시 측정 `C10/3` 동일)**:
  - `coarse`(`69,120` 스텝, 채택 `7/7`, 폐기 `0`, 최소 유휴 `0.7566`): `A=372.440 s`, `B=359.593 s`(`B/A=0.9655`), `6P=332.140 s`(`P/A=0.8918`), 최대 RSS `169,095,168 B`.
  - `fine`(`138,240` 스텝, 채택 `7/7`, 폐기 `2`건 보존 `4A#1`/`6P#1`, 최소 유휴 `0.7970`): `A=413.091 s`, `B=411.416 s`(`B/A=0.9959`), `6P=362.074 s`(`P/A=0.8765`), 최대 RSS `178,753,536 B`.
  - 계산 시간과 캐시 검증 시간을 분리 보고: 활성 `26,400 s` fresh `19.373 s` / isolated `19.806 s` / cache hit `0.0236 s`; `TRIP-CSV` fresh `19.772 s` / hit `0.1648 s`; `save/resume` `33.680 s`.

## 4. 검증 요약 및 `V02` 비차단 `MINOR` 7건 정직 공시

- **`V01/1 FAIL → C09/4 REOPEN → C09/5 PASS → C10/3 PASS → V01/2 PASS → V02/1 PASS → V03/1 PASS → P01/1 FAIL → C09/6 REOPEN → C09/7 PASS → C10/4 PASS → V01/3 PASS`**:
  - `V01/1` 클린룸에서 누락되었던 Q15 legacy fixture(`q15_c09_reuse_falsify.rs`)와 하드코딩된 `C09/1` 경로(`q16_c09_release_gate.rs`) 2건을 최소 3파일 수정(`q15_gate.rs::SUPERSEDED_Q15_SOURCES` 1행 추가 포함)으로 수리하고 `metroflow-rust` 4종 바이트 불변을 유지한 채 재봉인했다.
  - `P01/1`(PR #46 run `52170368258`, `e0275c0b`)에서는 `V03/1` 이후 저장소 `PLAN.json`이 `APPROVED`로 전환된 상태에서 `q16_c09_release_gate.rs`의 `build_stage` `else` 분기가 스테이징 복사본을 `CANDIDATE_READY`로 초기화하지 않아 `1/1,437` 시험이 실패했다. `C09/6`(`9503528a`)에서 해당 테스트 파일 `+6`줄만 수리(제품·솔버·프런트엔드·도구·형식증명 변경 `0`줄)하고 27항목 RC(`5ecec4fe...`) 및 양 `.tar.zst` 바이트 불변을 검증한 뒤 `C09/7`·`C10/4`·`V01/3`·`V02/2`·`V03/2`를 재실행했다.
- **`V01/3`**: Rust debug/release 각 `1,437 passed, 0 failed, 22 ignored`, `atlas_fabric_prod` `13/0`, Python `frontend/tests` `45 ran, OK (skipped=3)`, `test_artifact_dedup_runner.py` `5 passed`, Lean 4.36.0 `6` `leanchecker`·`6` `*CheckAxioms`(`0 sorry`, 표준 공리만; `Q16=14`), `27/27` 및 두 `tar.zst` 아카이브 바이트 완전 일치, 빈 `HOME` 설치·`diamond9` 4조합, Chrome CDP 4뷰포트 `24/24`, Git bundle(`fsck --full`) + POSIX `ZIP-LINK`(`14,372`항목=`14,264` regular + `102` exec + `6` symlink, 오차 `0`).
- **`V02/2`**: 별도 순수 Rust 검증기 `36/36` 변조 행렬 통과(`frontend/src/**/*.py` `11`파일, 금지 임포트 `0`, 13/13 독립 검산), 독립 읽기 전용 델타 감사(`cf04a6aa..a469796c`) **`PASS` (`0 BLOCKER, 0 MAJOR, 0 MINOR, 1 NIT`)** — 델타 `NIT` 1건: `mutations.tsv`의 음성 7행(`M26–M30`, `M32`, `M33`)이 `expected_substr` 없이 `observed_rc != 0`으로 fail-closed 검사함. 초기 전수 감사의 비차단 `MINOR` 7건은 향후 과제로 투명하게 공개한다:
  1. `validate_trip_table_csv`가 `mm.json`을 엄격 파싱 후 폐기하며 모든 행의 정적 열을 `manifest+mm`에서 개별 재유도하지 않음(`qim_exec_replay.rs:878`).
  2. `Q16.lean`의 `r01`/`r02`/`r09` 정리가 본문 인용보다 추상적·약함(`0 sorry`, 표준 공리만).
  3. `R06/1/measurement.md`의 `METROFLOW_QIM_EVENT_FAST=1` 표기와 `q16_perf.rs:436` `.env_remove` 불일치.
  4. `R03/1/ledger.md`의 `on_road * r` 표기와 엔진/검증기(atoms 직접 합산) 불일치.
  5. `metroflow-q10-product-integration.rs:450`의 `#native-data` 비엄격 `serde_json::from_str` 잔존(`qim_exec_replay.rs:655`는 엄격).
  6. 2단계 `--html-file` 원자적 복사 전 짧은 TOCTOU 창(이름 변경 후 재감사로 완화) 및 사후 검증 실패 시 롤백 미구현.
  7. `q16_perf.rs` `run_abbaab_6p` 재개/재집계 보강 여지 및 `serde_json::from_str::<TripRestart>` 직접 호출 시 `StrictVisitor` 우회 가능.
- **후보·설치 목록 해시**: `candidate.sha256` = `8f76ec3d0d8e34bee13eb0e865c32e09c2a6a81ba3e10da2a47023244a3f9999` (`199`항목), `installed.sha256` = `5ecec4feb2735959b436854ff255d757a887517fb1c9754f5d15c5a9905ae78a` (`27`항목).

## 5. Linux x86_64 설치

동일 태그 `v1.5.5`의 소스와 공개 자산 6종을 내려받아 Ubuntu 24.04 / Python 3.12 환경에서 검증한다.

```bash
sha256sum -c SHA256SUMS
mkdir metroflow-1.5.5
tar --zstd -xf metroflow-v1.5.5-x86_64-linux-cli.tar.zst -C metroflow-1.5.5
tar --zstd -xf metroflow-v1.5.5-x86_64-linux-python-frontend.tar.zst -C metroflow-1.5.5
cd metroflow-1.5.5
sha256sum -c ../installed.sha256
python3 -m venv env
env/bin/python -m pip install --no-cache-dir ./frontend
bin/metroflow plan validate --root "$SOURCE"
bin/metroflow q16 --root "$SOURCE" --require-approved
bin/metroflow-q16-release-gate --root "$SOURCE" --require-approved
env/bin/python -IB -m metroflow_frontend example/spatial.json --html --time-replay example/temporal.json --sha256 "$(sha256sum example/spatial.json | cut -d' ' -f1)" > view.html
```

## 6. `v1.5.4` 롤백 안내

기존 산출물·체크포인트·로그를 보존한 상태에서 별도 격리 경로에 `v1.5.4` 태그(`0486d21fcf94148e279e7f0398934113624830c7`) 자산을 복원하고 `SHA256SUMS`·`installed.sha256`을 확인한 뒤 `bin/metroflow-q15-release-gate --root <v1.5.4_source> --require-approved`로 점검한다. `v1.5.5`의 `TripRestart` v3(`UnboundedUpper`) 토큰과 2단계 HTML 캐시는 `v1.5.4`와 호환되지 않으므로 혼합하지 않고 `t=0`부터 재실행한다.
