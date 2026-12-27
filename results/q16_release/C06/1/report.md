# C06 1 PASS

- 순수 Rust `q16_perf.rs`, 독립 바이너리 `metroflow-q16-perf`, `metroflow qim-profile` 하위 명령을 구현해 `/proc/stat` `cols[0..8]`(guest/guest_nice 중복 제거), 0분모·역행 오류, `0.77` 정숙 대기, `0.75` 표본 경계, `ABBAAB+6P` 스케줄링, 폐기 원장, 중앙값·비율·`A==B` 상태 동치, 신선 대 적중 타이밍을 모두 Rust로 이전했다.
- `q16_c06_rust_profiler` 3/3(디버그·릴리스) 및 `env -i PATH=/nonexistent-no-python metroflow-q16-perf selftest` 통과(`python_used=false`, 현재 호스트 `guest_total=0`으로 과거 기록과 정확 일치, 합성 `guest>0` 편향 `+0.086111` 제거).
- Q16 Rust 백엔드 5개 핵심 파일 Python 실행 0건(기존 패키징·프런트엔드 시험용 3개 바이너리는 별도 분류).
- 선행 커밋: `b6babcf4f72fe43508151954648272f162d542b2`, diff SHA-256: `8297c703fd774fde3f41e8c5f8472ea6545cc483f68eb8090e5a7c09b95df7db`.

Q16-PARENTS R10@1@782f46e7460ad7cd1f7a6fda830be245a513ddf86506ba222517fce9d0d3566f
Q16-AUDIT 1e3b809614c22a2d8f8129ea42a4cbe036a2760fe115601a2ffedd8d4b73fd5a
