# MetroFlow v1.5.6

`v1.5.5`(`c5c0d05700439e42a7357c37483432f77e813c29`, 태그 객체 `93dbb76c683a7b4d6ba7172512fb6cdddfc064c7`, 트리 `74f35523589012d710d330162fad74089e04a408`) 독립 감사에서 확인된 결함 8건(`D01`–`D08`, `CASES.tsv` `89`계약: `17 POS` + `72 NEG`)과 혼용차로 교착의 최초 합법 승인 비예견적 개입(`D03`) 및 이중 격자(`1.25 s` coarse / `0.625 s` fine) 포함 극소 공동 원인·예방 개입 증명(`J01`)을 해결하고, `B00–B03 → R01–R10 → C01–C10 → V01–V03`을 완수했다. 과거 `v1.5.5`·`v1.5.4`·`v1.5.3`·`Q16`·`Q15`·`Q14`·`Q13`·`Q10`·`Q09` 승인 기록, `PLAN_1_5_5.json`(`20daaa924e22e012dcb90421061a52bddbe1d0bdb0c6acd7ffa5a9ad7bef29b7`), `artifacts/q16_release/candidate.sha256`(`8f76ec3d...`), `artifacts/q15_release/candidate.sha256`(`8d3dd567...`), `MetroflowQim.lean`, `tests/q13_budget.rs`, `tests/q14_review.rs`는 바이트 단위로 보존했다.

## 1. 해결된 `v1.5.5` 감사 결함 8건 (`D01`–`D08`, 순수 Rust 백엔드 / Python 프런트엔드)

- **`D01` (발행 승인 증거 닫힘 및 외부 핀 결속)**: `q17_gate.rs`가 `events.tsv → report.md (Q17-PARENTS, Q17-AUDIT, Q17-FILES) → audit.tsv / files.tsv → {ISSUE}.json → artifacts[]` 전 계층의 해시·경로·심볼릭 링크·중복 키·미등재 추가 파일·순환을 재귀 검증하며, 외부 고정 `--evidence-root-sha256`과 `--installed-manifest` / `--installed-manifest-sha256`(압축 해제 디렉터리 파일별 재해시 포함)로 내부 전체 재봉인을 차단한다.
- **`D02` (교착 증명 증서 독립 재구성)**: `q17_causal.rs` / `metroflow-q17-causal`이 차량 ID 변조, 접두 이전 해제, 선두 목록 삭제, 불가능한 발동 마스크, 모순된 `Y`/`P_H0`, 빈 상태 해시·빈 추적을 모두 거절하며 `R10` 사전 기대 `(code|stage|field)`로 판정한다.
- **`D03` (최초 합법 승인 비예견적 보류)**: 기본 `HoldMode::LawfulQ17`에서 후보 준비 완료만으로 보류하지 않고, 부작용 없는 경합 계산의 최초 합법 승자 경계에서 예약·서비스·점유 확정 직전에만 개입한다. 기존 `HoldMode::LegacyQ16PreCand`에서 차량 `26702`(`149→113`, offset `3`)가 여유 공간 `4.592083455756747 m < 5.0 m` 상태에서 `40,191.25 s`에 조기 보류(`uncontested_holds=426`)되던 문제를 재현하고, `LawfulQ17`에서 `40,194.94055087716 s`(`space=9.592083455756747 m >= 5.0 m`, `contested_holds=266`, `uncontested_holds=0`, 조기 보류 `0`)로 수리했다.
- **`D04` (공간·시간 프레임 및 외부 관측 앵커)**: `q17_io.rs`가 원본과 표시 프레임의 동시 위변조를 외부 관측 앵커로 차단(`OBSERVATION_ANCHOR_MISMATCH`)하고, `temporal.json` 스키마·피복성 검증(`TEMPORAL_SCHEMA`, `TEMPORAL_COVERAGE`) 및 직접 `--render-html` 캐시 미스의 구조화 `HTML_PENDING_REQUIRED`(`rc=2`) 거부를 강제한다. 기본·전용 통합 두 화면 모두 `96/96` 통과.
- **`D05` (캐시·입력 고정 및 이동표 재구성)**: 음수 `entered`, 잘못된 `leg`, 입력 불일치 이동표, 재봉인 캐시를 검출한다. 활성 `26,400 s` `TRIP-CSV`(`30,297`행, `sha256=5508d7860b6b1b8bd57a03908428930f19e5dfae6d0f17b83511b82ebd312a6d`) 새 실행/적중 일치.
- **`D06` (시각별 차량 원장·순환·배율 검증)**: 무차량 가짜 교착 순환, 중간 원장 변조, 잘못된 `totals`, `replica_scale` 범위(`r=1, 2, 64` 시험)와 실제 설정 불일치를 거절한다. 활성 `26,400 s` 표본: `3,507 = 1,671 + 109 + 1,663 + 64`(`residual=0`).
- **`D07` (순수 Rust 성능 계측·재집계)**: `q17_perf.rs` / `metroflow-q17-perf`가 빈 상태 배열, 잘못된 실행기 SHA, 실험군 누락, 슬롯·실험군 불일치, `python_used=true`(`PURE_RUST_VIOLATION`), `6P` 명시적 `locked_end`/`on_road_end` 누락(`CLEAN_FINISH_FAILED`)을 차단한다.
- **`D08` (독립 감사 사유 및 순차 전역 패스)**: `verify_mutations_semantic`이 `NO_TEST_EXECUTED → MUTATION_DUPLICATE → MUTATION_MISSING → kind∈{POS,NEG} → EXPECTATION_EMPTY → ABNORMAL_TERMINATION → per-row` 순서로 `M01`–`M36` 전체(특히 `M26`–`M30`, `M32`, `M33`)의 사유·단계·필드 일치를 강제한다. `V02` 활성 시 `R10/1/preregister.tsv` `125`개 사전 등록 키 전수를 검증한다.

## 2. 이론·형식 증명 및 혼용차로 교착 이중 격자 증명 (`J01`)

- **이론·Lean 4.36.0 증명**: `R01–R10` 정의·정리·반례·구현 대응을 완성하고 `formal/metroflow_qim_theorems/MetroflowQim/Q17.lean`(`22`개 정리)을 추가했다. `7/7 *CheckAxioms.lean`에서 총 **`103`**건(`19+21+6+11+10+14+22=103`)의 `#print axioms` 검사가 `0 sorry`·표준 공리만으로 통과했다.
- **이중 격자(`1.25 s` coarse / `0.625 s` fine) 전환 및 완전 탐색(`|U|=8`, `2^8=256`, `unexplored=0`)**:
  - 양 격자 동일 전환 시각: `first_p_b = 40,199.773282028014 s`, `first_p_h0 = 40,201.901065110374 s`, 보류 해제 시각 `HoldUntil = 40,205.91841669115 s`.
  - 동일 고정 배포 실행기(`01d60b56a803b8ca3debabc5fa83f8b42d4572846340ef47d10a91daf71a06dc`)로 전 분기 실행: `|F|=|E|=96`, `F==E`, `coarse F==fine F`, `fired_mask` 양 격자 일치, 미발동 기회 분기 `220`건.
  - 최소 교착 파괴 개입(`min_breaking_masks`) = 포함 극소 파괴 개입 = 최소 예방 개입(`min_preventing_masks`) = 포함 극소 예방 개입 = **`[34, 160]`**(크기 `2`; `34={26702,27132}`, `160={27132,26923}`).
  - 크기 최소 충분 원인(`min_sufficient_masks`) = **`[32]`**(`{27132}`, 크기 `1`).
  - 포함 극소 충분 원인(`inclusion_minimal_sufficient_masks`) = **`[32, 130]`**(`130={26702,26923}`). 단, `m=130`은 양 격자 모두 **`fired_mask=2`**이며 `40,500 s` 상태 해시가 `m=2`와 완전 일치(coarse `21d45ede...`, fine `ff3fe59b...`)하므로 **`scope=table_only, fired_mask=2`**로 투명하게 귀속했다.
  - 해제 시각 민감도(`40,204 / 40,208 / 40,212 s`)를 `[34, 160]`에 대해 검증했다.

## 3. 실제 도시 시뮬레이션·서비스·정책·성능 (`C09/5` · `C10/5`)

- **세 도시 24시간·CFL·형태·LUTI**: River(`ba178599...`, `rep1–3` `120.59–122.62 s`, `restart_28800` `99.53 s`), Coastal(`21315c90...`, `84.34–88.94 s`, `restart_28800` `77.22 s`), Valley(`a9d04743...`, `66.45–74.68 s`, `restart_28800` `56.53 s`) 전건 반복·재개 정확 일치, `locked_end=0`, `q16_match=true`. CFL 4도시(`10/5/2.5/1.25 s`) 및 River LUTI(`f339dc48...`, `built_sites=3`) 통과.
- **혼용차로 폐쇄 서비스(`service.tsv`)**: 기본 `CycleGuard::Causal`에서 `coarse`(`30,020/30,020`, `locked_end=0`, `on_road_end=6`, `108,000 s` 배출 잔여 `0`, `d2d_mean=6,564.941993 s`, `p95=17,032.804115 s`, `max_wait=21,347.412932 s`, `cg_holds=38,943`) 및 `fine`(`30,020/30,020`, `locked_end=0`, `on_road_end=6`, 배출 `0`, `d2d_mean=6,570.209384 s`, `p95=17,023.017332 s`, `max_wait=21,344.912932 s`, `cg_holds=103,586`) 모두 Q15/Q16 대비 악화 없음. 방어 해제 대조(`mixed_closure_legacy_off`)는 `locked_end=1`, `on_road_end=11,102`, 대중교통 완료 `4,813`을 재현했다.
- **96프레임 통합 화면**: 기본(`d39ace7f...`, HTML `4,623,538 B`)과 전용 통합(`feac135a...`, HTML `4,688,657 B`) 모두 `1t==8t`, `43,200 s` 재개 일치, `96/96` 원시+표시 앵커 1:1 일치.
- **비승격 opt-in 기능**: `bus_detour` 및 `route_spillback=causal_upstream`은 부작용으로 인해 기본값에 승격하지 않았다.
- **`C10/5` 순수 Rust `ABBAAB+6P` (`A`=`v1.5.5` `569999c5...`, `B`/`P`=`v1.5.6` `01d60b56...`, `PATH=/nonexistent`, `python_used=false`, 병렬/SIMD 미채택)**:
  - `coarse`(`7/7` 채택, 폐기 `0`, 최소 유휴 `0.9106`): `medA=330.307 s`, `medB=332.576 s`(`B/A=1.0069`), `medP=309.659 s`(`P/A=0.9375`), 최대 RSS `169,017,344 B`, `6P` `63,884/63,884`(`locked_end=0`, `on_road_end=0`, `cg_holds=4,292`).
  - `fine`(`7/7` 채택, 폐기 `0`, 최소 유휴 `0.8007`): `medA=381.390 s`, `medB=398.881 s`(`B/A=1.0459`), `medP=354.594 s`(`P/A=0.9297`), 최대 RSS `178,774,016 B`, `6P` `63,884/63,884`(`locked_end=0`, `on_road_end=0`, `cg_holds=4,577`).
  - 계산·캐시 검증 분리(`fresh_vs_cache_hit_verification_s`): `120 s` fresh `5.988 s`(격리 `5.412 s`) / hit `0.131 s`; `26,400 s` fresh `30.384 s`(격리 `38.284 s`) / hit `0.041 s`.

## 4. 자체 감사·수리 이력 및 비차단 잔여 한계 공시

- **수리 이력**: `V02/1 FAIL` (`M06`/`M09`/`M23`/`M31`/`M35`/`M36` 사유 코드·원자료 재검증·`MINOR 1–4`·`NIT 1–3, 7`) → `C01/5..C10/4` 수리; `V01/3 FAIL` (`.git` 없는 클린룸에서 `q17_v02_regressions.rs`의 `git archive` 호출 실패) → `C01/7..C10/5` 순수 Rust 디렉터리 복사로 수리 및 `PLAN.json` `CANDIDATE_READY` 초기화 강화(`0` 바이너리 바이트 변경).
- **`V01/4`**: `.git` 없는 HDD 클린룸에서 debug/release 각 **`1,539 passed, 0 failed, 22 ignored`**, `atlas_fabric_prod` `13/0`, Python `frontend/tests` `45 ran, OK (skipped=3)`, RC **`30/30`** 및 결정적 `.tar.zst` **`2/2`** 바이트 완전 일치, Lean 4.36.0 `7/7` (`103`개 `#print axioms`, `0 sorry`), 빈 `HOME`/새 venv 설치·`diamond9`(`10=10`)·`example_view.html`(`4,425,163 B`), Chrome CDP `24/24`, Git bundle(`fsck --full OK`) + POSIX `latest.zip`(`15,193`항목, 링크 `6`, 오차 `0`).
- **`V02/2`**: 독립 단일 파일 Rust 검산기 `indep_oracle` **`134/134 PASS`**(`R10` `125`키 + `V02_N01`–`V02_N09` `9`건, `independent.tsv` `10/10`), `metroflow-q17-release-gate verify-mutations` `ok=true`, 블라인드 읽기 전용 델타 감사 **`PASS` (`0 BLOCKER, 0 MAJOR, 1 MINOR, 6 NIT`)**.
- **비차단 잔여 `MINOR` 및 Q16 `MINOR` 7건 현황**:
  - 신규 델타 비차단 `MINOR 1`건: `q17_gate.rs::verify_installed_manifest`의 언팩 디렉터리 파일별 재해시 루프가 `base.join("bin/metroflow").exists()`로 게이트됨(매니페스트 SHA 핀 검증은 유지).
  - Q16 `#2`(Lean 범위)·`#4`(복제 단위) 해소, `#7` 부분 해소(`q17_perf` 순수 Rust 재집계 추가; `TripRestart` 직접 `serde_json` 잔존), `#1`(`mm` 정적 행 재유도)·`#3`(구 `R06/1` 문서 동결)·`#5`(구 `q10` 비엄격 JSON)·`#6`(2단계 HTML 롤백)은 범위 명시 후 향후 과제로 유지한다.
- **후보·설치 목록 해시**: `candidate.sha256` = `4aa5ed095ef425254ffe8810b5d2cf3c0571508ad2ae3af0421ddf75ac8dede2` (`302`항목), `installed.sha256` = `3aafd829226c7269b1d6f5270a2ae4dfa96dcedf9f70829dff83f6c533db6b43` (`30`항목).

## 5. Linux x86_64 설치

동일 태그 `v1.5.6`의 소스와 공개 자산 6종을 내려받아 Ubuntu 24.04 / Python 3.12 환경에서 검증한다.

```bash
sha256sum -c SHA256SUMS
mkdir metroflow-1.5.6
tar --zstd -xf metroflow-v1.5.6-x86_64-linux-cli.tar.zst -C metroflow-1.5.6
tar --zstd -xf metroflow-v1.5.6-x86_64-linux-python-frontend.tar.zst -C metroflow-1.5.6
cp installed.sha256 metroflow-1.5.6/installed.sha256
cd metroflow-1.5.6
sha256sum -c installed.sha256
python3 -m venv env
env/bin/python -m pip install --no-cache-dir --no-deps ./frontend
bin/metroflow plan validate-repo --root "$SOURCE"
bin/metroflow q17 --root "$SOURCE" --require-approved \
  --evidence-root-sha256 4aa5ed095ef425254ffe8810b5d2cf3c0571508ad2ae3af0421ddf75ac8dede2 \
  --installed-manifest "$PWD/installed.sha256" \
  --installed-manifest-sha256 3aafd829226c7269b1d6f5270a2ae4dfa96dcedf9f70829dff83f6c533db6b43
bin/metroflow-q17-release-gate --root "$SOURCE" --require-approved \
  --evidence-root-sha256 4aa5ed095ef425254ffe8810b5d2cf3c0571508ad2ae3af0421ddf75ac8dede2 \
  --installed-manifest "$PWD/installed.sha256" \
  --installed-manifest-sha256 3aafd829226c7269b1d6f5270a2ae4dfa96dcedf9f70829dff83f6c533db6b43
env/bin/python -IB -m metroflow_frontend example/spatial.json --html --time-replay example/temporal.json --sha256 "$(sha256sum example/spatial.json | cut -d' ' -f1)" > view.html
```

## 6. `v1.5.5` 롤백 안내

기존 산출물·체크포인트·로그를 보존한 상태에서 별도 격리 경로에 `v1.5.5` 태그(`c5c0d05700439e42a7357c37483432f77e813c29`) 자산을 복원하고 `SHA256SUMS`·`installed.sha256`을 확인한 뒤 `bin/metroflow-q16-release-gate --root <v1.5.5_source> --require-approved`로 점검한다. 기본 물리 `diamond9` 영수증은 `v1.5.5`와 `v1.5.6` 간 비트 일치하지만, Q17 합법 보류 인과 추적·외부 앵커 `temporal.json` 검증·`approval.json` 엄격 스키마는 버전 범위별로 분리되어 있으므로 혼합하지 않고 재실행한다.
