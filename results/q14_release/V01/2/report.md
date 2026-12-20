# V01 2 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `C10 5 PASS`(`6fa04cec3155bd06ab5e108fa996dcc0d6b431e9`, 후보 핀 `de9a03b0fd1064d7e0221f046395eaeb704248a9d152490dc210d7d62bfe5f38`)에 대한 깨끗한 `git archive HEAD` 격리 빌드, debug·release Rust 전체 시험, `atlas_fabric_prod`, Lean 4.36.0 전체 검증, 프론트엔드 단위 시험, Linux x86_64 2종 패키지·`installed.sha256`, 빈 HOME 설치, `diamond9` 대조 스모크, 두 96프레임 HTML 화면의 실제 Chrome 4뷰포트 감사를 완료했다. 선행: `V01 1 FAIL`, `C10 5 PASS`.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: 커밋 `6fa04cec3155bd06ab5e108fa996dcc0d6b431e9`, 트리 `f9e30133a306434cbc3a1fc9b654ff1830f04340`. `build.json` SHA-256 `79521e302d07b14e592eda4de705d684a7f6906eab319bddead9cebb3564d63c`.
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: 모든 Cargo 시험은 `--locked --offline --no-fail-fast -- --test-threads=4`, `CARGO_BUILD_JOBS=4`, `RAYON_NUM_THREADS=1`로 수행했다. `installed.sha256` 23개 항목(바이너리 7종, PyO3 `_metroflow_rust.so`, `example/{diamond9,spatial,temporal}.json`, `frontend/`)은 두 `tar.zst`의 중복·누락 없는 정확 합집합이다.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시:
  - Rust workspace debug: `1,389 passed, 0 failed, 22 ignored` (`rc=0`)
  - Rust workspace release: `1,389 passed, 0 failed, 22 ignored` (`rc=0`)
  - `atlas_fabric_prod` release: `13 passed, 0 failed, 0 ignored` (`rc=0`)
  - Lean 4.36.0 `lake build`·`lake env leanchecker MetroflowQim`·4개 `*CheckAxioms.lean`: `57`개 정리 전건 표준 공리만, `0 sorry` (`rc=0`)
  - Python 3.12 frontend `unittest`: `45 ran (42 passed, 3 skipped), 0 failed` (`rc=0`)
  - 패키지 SHA-256: `cli.tar.zst` `f79bbbadf2be751b76046a30480358930c32ea7bff8d9f4b0f29969412544ef2`, `python-frontend.tar.zst` `7f8b3b4895c6de422069b1fe0050c0852b2db1704c465cdc590ab1c05cb9a147`, `installed.sha256` `54e1ad9333b6c7c2191534a952101a8b5e8d256f9adbf50241c334d449fb1e76`.
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: 빈 HOME 오프라인 언팩 후 `sha256sum -c installed.sha256` 통과, PyO3 `_metroflow_rust.so` `python3 -IB` import 통과, 설치본 `metroflow plan validate`·`metroflow-q14-release-gate` 통과(`CANDIDATE_READY`, `593` 항목), `diamond9` 증인 스모크(`off.json` `3e1ac141...`, `on.json` `2cb83c1d...`) 통과. 두 96프레임 HTML(`default_product.html`, `combined_dyadic_causal_dedicated.html`)에 대해 격리 프로필 headless Chrome CDP 감사를 4뷰포트(`1280x720`, `1920x1080`, `2560x1440`, `390x844`) × 프레임 `0`(`900 s`)·`47`(`43,200 s`)·`95`(`86,400 s`)로 수행했다. 두 화면 모두 옵션 `96`개(`00:15:00 · 900 s` ~ `24:00:00 · 86400 s`), 콘솔 오류 `0`, 예외 `0`, `NaN`/`undefined` 없음, 전 뷰포트 가로 오버플로 `false`, 프레임 `95` 실측 `Atoms on road: 6`, `Pending: 0`, `Recorded checkpoint: 86400 s. delta frame; no interpolation.` 확인. PNG 스크린샷 4장 육안 점검 통과. (참고: 전용 browser 서브에이전트는 기존 사용자 Chrome `DevToolsActivePort` 부재로 연결 불가하여 격리 프로필 headless Chrome CDP로 직접 검증했다. 빈 HOME venv `pip install --no-cache-dir`는 빌드 격리로 setuptools를 가져와 설치했다.)
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: `V01 2` debug+release+Lean+빌드 약 `14m6s` (`CARGO_BUILD_JOBS=4`), 임시 전개본 정리 완료, 실제 호스트 절대경로 누출 0건.
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: `V01 2 PASS` 완료. 다음 실행 노드는 독립 읽기 전용 감사 및 7면 외부 적대적 파쇄 시험을 수행하는 `V02`.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: 직전 원격 커밋 `6fa04cec3155bd06ab5e108fa996dcc0d6b431e9` 일치 확인. 명시 스테이징 커밋·일반 push.
