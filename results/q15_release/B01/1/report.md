# B01 1 PASS

## 판정

- 질문과 범위: 격리된 `v1.5.3`(`aa040e1f1f1ed56d0d20d559c25b12f7802604a8`) 원본에 무변경 `q14_review.rs`를 복사해 debug와 release 양 프로필에서 7개 시험 중 정상 대조 1 PASS, 결함 반례 6 FAIL을 재현한다. 본 노드는 4개 경로/재시작 반례의 실패 위치·원인·정상 대조를 고정하며 2개 공간 프레임 반례는 `B03`과 공유 실행 근거를 사용한다.
- 관측(두 프로필 동일): 종료 코드 `101`, `1 passed; 6 failed`.
  - 통과: `frame_positive_and_negative_control`
  - 실패(경로·재시작 4건):
    1. `overflow_must_not_hide_a_finite_better_path`: 유한 입력 `[1, 1e308, 59, 1.5e308, 1]`, 셀 1 bin 0 지연 `1e308`에서 합법 `0→2→1→4` 비용 `1e308 s`를 놓치고 `[0, 3, 4]` `1.5e308 s`를 `Exact`로 오인증(`q14_review.rs:125`).
    2. `restart_must_bind_original_domain`: 중단 토큰의 `domain`만 `SimpleCell→Walk`로 변경해 재시작 시 `103.0 s`가 `Ok((Exact, 61.0, 61.0))`으로 변조 수용(`q14_review.rs:92`).
    3. `public_replay_matches_compiled_on_unsorted_turns`: `succ[0]=[2,1]`에서 컴파일 경로는 `2 s`, 공개 `ExPostGraph::replay_path`는 `Err("disallowed turn in path")` 반환(`q14_review.rs:58`).
    4. `public_replay_rejects_bad_start_without_panic`: 2셀 그래프 `[2,1]`, `start=2`에서 `crates/metroflow-control/src/q10_theory.rs:304:26` panic(`q14_review.rs:64`).
  - 실패(공간 프레임 2건, `B03` 상세): `frame_sha_must_exist`, `frame_display_totals_must_agree`.
- 정상 대조: 무변경 `TripRestart` `103.0 s`, 정렬/컴파일 `replay_path` `2.0 s`, `frame_positive_and_negative_control` PASS.
- 컴파일 오류·오프라인 누락·디스크 오류 0건. 다음 준비 노드: `R01`, `R02`.

## 재현

- 격리 원본: `aa040e1f1f1ed56d0d20d559c25b12f7802604a8` (트리 `26e99f478da537906d4002ec7193297e6f8b108d`, `/dev/shm/mf-q15-red-v153`)
- `q14_review.rs` SHA-256: `347ed88029332b51960b5dae9e99a37f123b95ed109d67d2e9fe8368d267507f`
- 명령: `cargo +stable test --locked --offline [--release] -p metroflow-control --test q14_review -- --nocapture --test-threads=1` (양쪽 exit `101`)
- 산출물: `results/q15_release/B01/1/red-api.json` (SHA-256 `a9174543acdbf37c8c58c0c6f0067962db1bea9caf3dba672b425f30646c86aa`), 원시 로그 `$EXT_WORK/work/b01/q14_review_{debug,release}.log`

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|B00|1|d341ac4465949f4216c3818bd20689025ec77a0016f14d2d741483aac659fa31|baseline.json 570171ee8575e9cd345d91a5a07f35689a343dd6831129b38f27f9770291bb04|
