# P01 1 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `V03 1 PASS`(`41d090980184d46a2b5d4cb9f175ae6918ec7d18`)를 보호 PR #44로 `main`에 병합하고, PR 및 병합 커밋 양쪽의 `product CI`(`ci gate`) 성공과 후보/병합 tree 완전 일치를 확인한 뒤 게시 증거 브랜치 `research/metroflow-q14-publication-evidence`로 분리했다.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `CANDIDATE_SHA=41d090980184d46a2b5d4cb9f175ae6918ec7d18`, `MAIN_SHA=aa040e1f1f1ed56d0d20d559c25b12f7802604a8`, 공통 트리 `26e99f478da537906d4002ec7193297e6f8b108d`. `pr.json` SHA-256 `afa357271f6abea231a77d5b5c2891eaf1bd0c5c5ac8ba42abe8188412f78ec3`, `ci.json` SHA-256 `ef70ca6d3bbe118b0ea012701c9cf3500da2afbe4867e7d9bb9c1808429730a8`.
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: `P01`–`P03` 게시 증거 커밋은 `main`을 변경하지 않고 `research/metroflow-q14-publication-evidence`에만 기록한다.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: PR #44 `product CI` 실행 `50671936254`(`python frontend tests` 1m6s, `rust workspace tests` 13m42s, `ci gate` 4s, `success`), `main` `product CI` 실행 `50673441037`(`python frontend tests` 1m23s, `rust workspace tests` 20m22s, `ci gate` 4s, `success`), 병합 후 `metroflow plan validate --root .`·`metroflow-q14-release-gate --root . --require-approved` 전건 `rc=0`.
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: `CAND_TREE == MAIN_TREE`(`26e99f478da537906d4002ec7193297e6f8b108d`), 양쪽 `ci gate` 모두 `success`.
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: PR CI `13m41s`, `main` CI `21m9s`, 호스트 절대경로 누출 0건.
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: `P01 1 PASS`. 다음 실행 노드는 주석 태그 `v1.5.3` 및 6개 공식 자산 배포를 수행하는 `P02`.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: `origin/main` == `aa040e1f1f1ed56d0d20d559c25b12f7802604a8`. `POST` 브랜치 명시 스테이징 커밋·일반 push.
