# V02/2 독립 적대적 감사 및 델타 재감사 보고서

- **대상**: `HEAD=f48bd1eef1cf451a8b33aade27993f75ede2fd57` (수리 델타 `939a093a..f48bd1ee`), `candidate.sha256=4aa5ed095ef425254ffe8810b5d2cf3c0571508ad2ae3af0421ddf75ac8dede2` (`302`항목), `installed.sha256=3aafd829226c7269b1d6f5270a2ae4dfa96dcedf9f70829dff83f6c533db6b43` (`30`항목).
- **판정**: **`PASS`** (`BLOCKER=0`, `MAJOR=0`, `MINOR=1` 비차단 공시, `NIT=6`).

## 1. 독립 단일 파일 Rust 검산기 (`indep_oracle`, `rustc --edition=2021 -O -D warnings`)

- `mutations.tsv`: **134/134 PASS** (`19 POS`, `115 NEG`, `0 FAIL`, `0` 중복, `0` 빈 기대값, `0` 비정상 종료, `0` 부작용, `0` 사유 불일치).
  - `R10/1/preregister.tsv` `125`개 사전 등록 키 전체(`D01`–`D08` `89`건 + `M01`–`M36` `36`건 라이브 `PATH=/nonexistent` CLI 실행) **0건 불일치**.
  - 신규 적대적 변이 `V02_N01`–`V02_N09` `9`건 라이브 `PATH=/nonexistent` CLI 실행(미지의 `DAG` 의존, 중복 간선, 외부 루트 핀 대비 내부 전체 재봉인, `DAG.tsv` 심볼릭 링크, 압축 해제 설치본 내 바이너리 1바이트 변조, 중복 변이 ID 우선 검사, `130` 누락, `files.tsv` 미등재 추가 파일, `Q17-PARENTS` 변조).
- `independent.tsv`: **10/10 PASS** (`candidate.sha256` `302/302`, 양 격자 `J01` 전수 재계산 `F=E=96`/`prev=[34,160]`/`minS=[32]`/`incS=[32,130]`, `C10/5` `ABBAAB+6P` 원시 중앙값·동치 재계산, `frontend/src/**/*.py` `11`파일 금지 임포트 `0`, `q17_v02_regressions` `6/6`).
- `PATH=/nonexistent` `metroflow-q17-release-gate verify-mutations`: `{"mutations_verified":134,"ok":true}`.

## 2. 블라인드 읽기 전용 델타 감사 (`research` subagent)

- `crates/metroflow-rust/`, `frontend/`, `formal/` 변경 `0`줄 확인.
- `q17_gate.rs` (`M06`, `M09`, `M23`, `M35`, `M36`, `J01` 원자료 재검증, `MINOR 1–4`, `NIT 1–3, 7`) 및 `qim_exec_replay.rs` (`M31` 구조화 JSON) 완화·우회 `0`건 확인.
- `q17_v02_regressions.rs`의 순수 Rust 비-git 스테이징·`CANDIDATE_READY` 초기화 및 CI 이식성 확인.
- `Lean 4.36.0` 디스크 검증: `7`개 `*CheckAxioms.lean` 파일 총 **`103`**건(`19+21+6+11+10+14+22=103`, `Q17=22`정리, `0 sorry`, 표준 공리만).
- `events.tsv` 전 행 해시·순서 무결성 및 `V02/1 FAIL`, `C01/4 REOPEN`, `C05/3 REOPEN`, `V01/3 FAIL`, `C01/6 REOPEN` 이력 보존 확인.

## 3. 비차단 잔여 `MINOR` 및 Q16 `MINOR` 7건 상태 공시

- **신규 델타 비차단 `MINOR` 1건**: `q17_gate.rs::verify_installed_manifest`가 언팩된 설치본의 파일별 재해시 루프를 `base.join("bin/metroflow").exists()`로 게이트함(심볼릭 링크가 끊기거나 `bin/metroflow`가 삭제된 디렉터리와 매니페스트만 넘기면 루프 생략 가능; 향후 `entries.iter().any(|(_, rel)| base.join(rel).symlink_metadata().is_ok())` 또는 명시 옵션으로 보강 권장).
- **신규 델타 `NIT` 6건**: `load_preregister_keys` 명시 `125`/중복 검사(`R10/1`은 후보 핀 고정으로 완화), `check_service_tsv_q17` 동일 격자 중복 행 거부, `check_raw_artifacts_q17`의 `raw_attempts=None` 및 다중 `6P` 행 검사, `M31` stderr의 JSON 뒤 평문 보조 행, `q17_v02_regressions.rs`의 미사용 `let _ = json!` 및 `m23`/`m35` 과거 시드 픽스처 참조.
- **Q16 이전 `MINOR` 7건** (`controls.tsv`): `#2` Lean 범위·`#4` 복제 단위 해소, `#7` 부분 해소(순수 Rust 재집계 추가; `TripRestart` 직접 `serde_json` 잔존), `#1`(`mm` 정적 행 재유도)·`#3`(구 `R06/1` 문서 동결)·`#5`(구 `q10` 비엄격 JSON)·`#6`(2단계 HTML 롤백 미구현)은 범위 명시 후 향후 과제로 유지.
