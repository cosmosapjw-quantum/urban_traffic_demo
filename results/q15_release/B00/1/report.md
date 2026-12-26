# B00 1 PASS

## 판정

- 질문과 범위: v1.5.3 기준 태그·`main`·개정 Q15 계획(`20f3edd7ef65254b57ad5d623eec680039aae9b4`)·기존 `research/metroflow-artifact-dedup-20261221` 미커밋/미추적 파일 보존·독립 구현 브랜치 `research/metroflow-q15-v154` 출발·저장공간 및 백업 복원성을 고정한다.
- 관측:
  - `v1.5.3` 주석 태그 `c9f4fdc547b71debcb2bc816f98934c6badc46c4` → `aa040e1f1f1ed56d0d20d559c25b12f7802604a8`(`origin/main`), 트리 `26e99f478da537906d4002ec7193297e6f8b108d`, `docs/qim/PLAN.json` SHA-256 `d29205d21650dbe771c45129b5a47d249270a30142c68a8a1f3f0445e79776d4`.
  - 최초 계획 `402003ec7bdb7035cf1c7c693a64461daadd16e3`의 부모가 `aa040e1f`이며 개정 계획 `20f3edd7ef65254b57ad5d623eec680039aae9b4`(트리 `2e1ead1bd13fbc3426a4403e68f22148b01ab1ad`)는 `docs/qim/q15_release_20261221/` 외 제품 파일 차이 0건이다.
  - 기존 작업 위치(`4c43bb29f49776b022ca79205ff4661e2ab09c6a`, `research/metroflow-artifact-dedup-20261221`)는 reset·stash·삭제·브랜치 전환 없이 그대로 두고, 6개 수정/미추적 파일(모드·바이트·SHA-256·staged/unstaged diff)을 `$EXT_WORK/preserved_dedup_worktree/dirty_and_untracked.tar`로 독립 보존한 뒤 POSIX tmpfs 격리 복원에서 6/6 해시 및 모드 일치를 확인했다. `REPLAY_AUDIT_KO.md`의 5개 도구/설정 기준 해시와 전부 일치한다.
  - 기존 Q14 백업(`metroflow_q14.bundle`, `latest.zip`) 검증 완료(`git bundle verify` OK, `testzip()` OK).
  - 계획 검사기 `check`(22 passed)·`trace_plan`(5 passed) 빌드 및 초기 상태 `recorded=0/30 ready=B00 release_verified_by_tool=false` 확인.
- 남은 한계 및 환경 주의: 원격 Debian 백업 장비(포트 22)가 SSH 연결 시간초과로 현재 응답하지 않아 독립 물리 디스크 `$EXT_WORK/backup`을 1차 독립 백업으로 사용한다. `/` 여유 공간은 `154,603,745,280 B`(150 GB 바닥 대비 watch 구간)이므로 대용량 원자료·번들·백업은 `$EXT_WORK`(`1.49 TB` 여유), POSIX 권한/링크 검증 및 임시 재현은 `/dev/shm`(`16.4 GB` 여유)을 사용한다.
- 다음 준비 노드: `B01`, `B02`, `B03`.

## 재현

- 소스 commit/tree: `20f3edd7ef65254b57ad5d623eec680039aae9b4` / `2e1ead1bd13fbc3426a4403e68f22148b01ab1ad` (깨끗한 worktree `$WT_Q15`, 브랜치 `research/metroflow-q15-v154`)
- 도구: `rustc 1.100.1 (20ddd0171 2026-11-25)`, `Python 3.12.3`, `Lean 4.36.0`, `Cargo.lock` SHA-256 `fb86f63e28c9d1f996b84b52447008f2e70ce760fc11e71cfe50c687a48a8813`
- 산출물: `results/q15_release/B00/1/baseline.json` (SHA-256 `570171ee8575e9cd345d91a5a07f35689a343dd6831129b38f27f9770291bb04`)
- 보존 스냅샷: `$EXT_WORK/preserved_dedup_worktree/dirty_and_untracked.tar` (6개 파일 모드·해시 복원 대조 통과)
- 종료 코드: `0` (시작 점검, 보존 복원 검증, Q14 백업 검증, worktree 생성, Rust 도구 단위시험 및 상태 확인 전건)
- 쓰기 바이트: Git 추적 보고서/JSON < 10 KB, `$EXT_WORK` 보존 사본 < 1 MB

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|부모 없음|-|-|-|

- 기존 `v1.5.0`–`v1.5.3` 태그·Q14 게시 증거(`4c43bb29`)·원래 V03 `SUPERSEDED`·초기 Coastal 8h `FAILED`·개정 Coastal 12h `VERIFIED_SCOPED` 불변 유지.
- 직전 push 원격 확인: 본 커밋은 구현 브랜치 `research/metroflow-q15-v154`의 최초 노드 커밋이며 커밋 직후 일반 push 및 원격 SHA 일치 확인 후 외부 ACK를 기록한다.
