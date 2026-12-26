# C01 1 PASS

## 판정

- 질문과 범위: `docs/qim/PLAN.json`(`1.5.3`, `d29205d2...`)을 `artifacts/q15_release/PLAN_1_5_3.json`으로 바이트 보존하고, 활성 버전을 `1.5.4`(`CANDIDATE_READY`, `release_accepted: false`)로 분리했으며, `q14_gate::validate_retained` 및 신규 `q15_gate`/`metroflow-q15-release-gate` 골격을 추가했다.
- 핵심 결과: 기존 `v1.5.3` 격리 트리는 `metroflow-q14-release-gate --require-approved`에서 `rc=0`(`593` 항목), 새 `v1.5.4` 트리는 `metroflow plan validate-repo` `rc=0`, `q14` 게이트 거부(`rc=1`), `q15` 미완 후보 및 `--require-approved` 거부(`rc=1`)를 모두 확인했다.
- 회귀 시험: `cli`(13/13), `q08_archive_port`(1/1), `q08_convergence_dag`(2/2), `q13_gate`(2/2), `q14_gate`(10/10) 전원 통과.
- 보존: 기존 Q14/Q13 원본 해시와 `candidate.sha256`/`approval.json`을 덮어쓰지 않고, 교체된 12개 소스만 `SUPERSEDED_Q14_SOURCES`에 명시했다. 다음 준비 노드: `C02, C03`.

## 재현

- 산출물: `results/q15_release/C01/1/migration.json` (SHA-256 `faefd3812256a45537e8ec8dea3c56142c8a32fe01b39efcfe05a6651ed85420`)
- 명령: `cargo +stable test --locked --offline -p metroflow-control --test q14_gate --test q13_gate --test q08_archive_port --test q08_convergence_dag --test cli`

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|R10|1|8e68e92673a3f6d09483f99a89fa90813541d13be407d29fc818d8873f8483ef|preregister.json 2a2412e568522b2d98e2bd97a3048c68d3ade7aacaf561935967312d3de08fff|
