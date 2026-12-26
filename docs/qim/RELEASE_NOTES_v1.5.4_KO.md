# MetroFlow v1.5.4

`v1.5.3`(`aa040e1f1f1ed56d0d20d559c25b12f7802604a8`)에서 독립 감사로 확인된 제품 결함 6건과 로컬 재생·도구·계산 경계 감사 항목 7건을 수리했다. 과거 `v1.5.3`·`v1.5.2`·`Q13`·`Q10`·`Q09` 승인 기록, `docs/v1/PLAN.json`, `MetroflowQim.lean`(`011809b1...`), `tests/q13_budget.rs`(`dc7f0a89...`)는 바이트 단위로 보존했다.

## 1. 수리된 기존 제품 결함 6건 (`q14_review.rs` debug/release 각 1/6 → 7/7)

1. **유한 입력 중간 오버플로 오인증 차단 (`C02`)**: `[1, 1e308, 59, 1.5e308, 1]`·지연 `1e308` 반례에서 `0→2→1→4`의 `1e308 s`를 정확히 `Exact` 인증하며, 전 경로 비유한 오버플로는 명시적 오류로 종료한다.
2. **TripRestart 원 질의 도메인·정체성 결합 (`C03/3`)**: 중단 토큰의 도메인·원 질의 필드를 봉인에 결속하되, `R02/1/identity.md` §1.1의 불변 튜플 `Q` 바깥 일시 경계 필드 8종은 제외해 기존 `q13_budget` 회귀(`3/3`)와 단일 필드 변조 거부를 동시에 만족한다.
3. **무정렬 회전 공개 재생 일치 (`C03/3`·`C04/2`)**: 공개 `replay_path`가 회전 순열과 무관하게 컴파일 경로와 일치(`2.0 s`)하고 금지 회전은 양 경로 모두 거부한다.
4. **잘못된 시작 정점 ID 무-panic 거부 (`C03/3`)**: 모든 위치의 잘못된 정점 ID를 인덱싱 전에 오류로 반환한다.
5. **원본 공간 상태 해시 누락 차단 (`C07/2`)**: 96프레임 계약(`900..86,400 s`)에서 원본 `state_digests[].sha256` 삭제 시 즉시 거부한다.
6. **공간 프레임 표시 집계 검증 (`C07/2`)**: `max_atoms`·`nonempty_links` 단일 변조 및 동시 누락을 원시 셀 합산 대조로 차단한다.

## 2. 수리된 추가 감사 항목 7건 (Rust backend / Python frontend 엄격 경계)

- **`CACHE-SUM` (`C03/3`·`C09/2`)**: 캐시 요약의 `vehicles_completed=999` 변조를 거부하고 Rust가 검증한 원자료 `day.json`에서 요약을 재산출한다.
- **`CACHE-SET` (`C03/3`·`C09/2`)**: `day.json`과 목록 행을 동시 삭제해도 요청 기반 독립 필수 파일 집합으로 거부한다.
- **`RESTART-TIME` (`C03/3`·`C09/2`)**: `30,90,120`(`ckpt=60`) 및 활성 `26,400 s` `10000,26400`(`ckpt=25200`) 체크포인트 재개에서 중간 관측 시각과 최종 상태 해시가 직접 실행과 일치한다.
- **`TRIP-CSV` (`C07/2`·`C09/2`)**: 캐시 적중 시에도 새 경로의 `METROFLOW_QIM_TRIP_TABLE`·`TRIP_CAUSES`·`MOVE_TRACE`를 바이트 동일하게 생성한다.
- **`HTML` (`C07/2`·`C09/2`)**: `--city` 누락 상태에서 `--render-html` 요청을 사전 거부(`rc=2`)하고, 정상 새 실행·캐시 적중 모두 `view.html`을 동일하게 제공한다.
- **`ZIP-LINK` (`C10/2`·`V01/2`)**: Git 모드 `100644`/`100755`/`120000`(기존 링크 6개)과 중첩 `SHA256SUMS` 12개를 보존하고 탈출 symlink를 차단한다. `v1.5.3`(`13,853`항목)과 후보(`13,995`항목) 전체 트리 Linux `unzip` 복원 오차 `0`.
- **`RUST-LEDGER` (`C03/3`·`C09/2`·`V02/1`)**: 차량 합계·보존 잔차(`u128` 2단계 검사)·원장 판정을 Rust `metroflow qim-ledger`로 이관했다. `tools/metroflow_exec.py` 및 `frontend/src/**/*.py`에 과학 계산 라이브러리 임포트 `0`건, Python 계산 fallback `0`건.

## 3. 과학적 검증, 비승격 기능 및 정직한 한계

- **혼용차로 인과 재감사 (`R04`·`C05/2`)**: 누락된 `12,422`개 사건을 복원해 단일 사건 `seq=26923` 최초성 주장을 철회했다. 기본 `CycleGuard::Causal` 하에서 `coarse`·`fine` 모두 `locked_end=0`, 대중교통 `30,020/30,020`, `on_road_end=6`, `108,000 s` 배출 잔여 `0`을 유지한다(`legacy_off`는 `locked_end=11,102`로 교착 유지).
- **비승격 opt-in 기능 (`candidate_promoted_to_default=false`)**: `bus_detour`(`C06/2`) 및 `route_spillback=causal_upstream`(`C08/2`)은 기본값에 승격하지 않았다. `candidate_upstream_on`은 `286,130`개 경로 재인증에서 외출 후회 `[3345.160, 3407.809] s`(`off` 대비 `+1180.540 s`, `fixed` 대비 `+1280.530 s`, 첨두 `[5514.460, 5615.225] s` `off` 대비 `+1455.403 s`, 도로 실측 평균 `5649.084 s`, `p90=10583.638 s`, `p95=11400.249 s`)를 기록했으나 `maxw` 악화(`33337.095 s` vs `32368.190 s`) 및 `cycle_guard` 보류 급증(`559,668` vs `0`)으로 기본값 승격을 차단했다. `uncontrolled_q08_enroute_on`은 `[5600.820, 5675.561] s`로 `PROVEN_REGRESSION`이다.
- **문구 오기 정정 공시**: 기존 푸시된 `results/q15_release/C08/1/report.md`의 3개 문구 오기(첨두 여유를 외출 여유로, `p90`을 `p95`로 표기)는 이력을 고치지 않고 `C08/2/report.md`에서 정확히 정정했다(`C08/1/policy.json` 원자료는 무결).
- **검증 범위 (`C09/2`·`C10/2`·`V01/2`·`V02/1`)**: 3도시 원 계약(인구 10만, 86,400 s, 3회 독립 반복·28,800 s 재시작), CFL `15/15`, LOTO `109×2`, 96프레임 두 화면 Chrome 4뷰포트 육안 검수, `rust_debug`/`rust_release` 각 `1,415/1,415`(`22 ignored`), `atlas_fabric_prod` `13/13`, Lean 4 5모듈·5 `leanchecker`·5 `*CheckAxioms`(`0 sorry`), `V02/1` 독립 재감사 `0 BLOCKER · 0 MAJOR · 4 MINOR` 및 30건 단일 변조 공격 행렬 통과. `metroflow-qim-run` 바이너리는 `v1.5.4`에서도 `c8696ba0...`로 무변경이므로 별도 구현 가속 주장은 하지 않는다.
- **후보/승인 메타데이터**: `candidate.sha256` = `8d3dd5670300a0dc3a7186769be6a6e17f173c3d90d421cbf004b8f10e2704d5` (`107`항목), `approval.json` = `d44d567aea507e7671b8d81284150f838c4860ff6ca643bb39f33fc91f22f516`.

## 4. Linux x86_64 설치

동일 태그 `v1.5.4`의 소스와 공개 자산 6종을 내려받아 Ubuntu 24.04 / Python 3.12 환경에서 검증한다.

```bash
sha256sum -c SHA256SUMS
mkdir metroflow-1.5.4
tar --zstd -xf metroflow-v1.5.4-x86_64-linux-cli.tar.zst -C metroflow-1.5.4
tar --zstd -xf metroflow-v1.5.4-x86_64-linux-python-frontend.tar.zst -C metroflow-1.5.4
cd metroflow-1.5.4
sha256sum -c ../installed.sha256
python3 -m venv env
env/bin/python -m pip install --no-cache-dir ./frontend
bin/metroflow plan validate --root "$SOURCE"
bin/metroflow q15 --root "$SOURCE" --require-approved
bin/metroflow-q15-release-gate --root "$SOURCE" --require-approved
env/bin/python -IB -m metroflow_frontend example/spatial.json --html --time-replay example/temporal.json --sha256 "$(sha256sum example/spatial.json | cut -d' ' -f1)" > view.html
```

## 5. v1.5.3 롤백 안내

기존 산출물·체크포인트·로그를 보존한 상태에서 별도 격리 디렉터리에 `v1.5.3` 태그(`aa040e1f1f1ed56d0d20d559c25b12f7802604a8`) 자산을 복원해 `SHA256SUMS`와 `installed.sha256`을 확인한 뒤 `bin/metroflow-q14-release-gate --root <v1.5.3_source> --require-approved`로 점검한다. `v1.5.4` opt-in `causal_upstream` 캐시 및 변경된 `TripRestart` 토큰은 `v1.5.3`과 섞지 않고 `t=0`부터 재실행한다.
