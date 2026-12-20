# P02 1 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: 승인된 `main` 커밋 `aa040e1f1f1ed56d0d20d559c25b12f7802604a8`에 주석 태그 `v1.5.3`을 생성·푸시하고, 태그 소스에서 재빌드한 6개 공식 산출물을 초안 검증 후 정식 `Latest` GitHub Release로 발행했다.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: 태그 객체 `c9f4fdc547b71debcb2bc816f98934c6badc46c4`, peeled `aa040e1f1f1ed56d0d20d559c25b12f7802604a8`, 트리 `26e99f478da537906d4002ec7193297e6f8b108d`. `release.json` SHA-256 `ce0b0294b8fc923210ddb9e52e2179ca42a8c3c15951cc770ce3d11287238012`, URL `https://github.com/cosmosapjw-quantum/urban_traffic_demo/releases/tag/v1.5.3`.
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: 초안(`isDraft=true`, 자산 6개) 확인 후 정식(`isDraft=false`, `isPrerelease=false`, `releases/latest` == `v1.5.3`, 자산 6개) 승격 및 원격 재다운로드 6개 전체 비트 동일 검증을 완료했다. 기존 태그 `v1.5.0`–`v1.5.2` 무변경.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: `git archive v1.5.3` 재빌드·`metroflow-q14-release-gate --require-approved`(`rc=0`), `gh release create --draft --verify-tag`, `gh release edit --draft=false --prerelease=false --latest`, `gh release download v1.5.3` + `sha256sum -c SHA256SUMS` 전건 `rc=0`.
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: 6개 자산(`cli.tar.zst`, `python-frontend.tar.zst`, `installed.sha256`, `Q14_RELEASE_MANIFEST.json`, `RELEASE_NOTES_v1.5.3_KO.md`, `SHA256SUMS`) 전건 원격 재다운로드 SHA-256 일치.
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: 빌드·패키징 약 `1m59s`, 임시 재다운로드 검증 폴더 제거 완료, 호스트 절대경로 누출 0건.
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: `P02 1 PASS`. 최종 검증 노드인 `P03`(빈 HOME 원격 재설치 및 독립 백업 복원)으로 진행한다.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: 직전 `POST` 커밋 `79367128033970bbd020f831e3ca466649f0726b`, `origin/main` `aa040e1f1f1ed56d0d20d559c25b12f7802604a8` 일치.
