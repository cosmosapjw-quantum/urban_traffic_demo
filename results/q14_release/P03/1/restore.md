# P03 1 독립 백업 복원 검증

복원 검증은 원본 저장소와 분리된 임시 경로(`<tmp_restore>`)에서, 원격 GitHub Release `v1.5.3`에서 비인증 공개 다운로드로 재설치한 바이너리(`<tmp_reinstall>/install/bin/*`)로 실행했다.

## 1. 독립 ZIP 백업 (`latest.zip`, `.git` 제외)

- 아카이브 SHA-256: `ad0c8e87a16ba99a7ebf9aa9e13c24698345052c925dcc0dba99d3e045ced19e` (`V03` 시점 스냅샷, `docs/v1/PLAN.json` 포함)
- `.git` 부재 확인: `ZIP_NO_GIT_OK` (`test ! -e <tmp_restore>/from_zip/.git`, `rc=0`)
- `docs/v1/PLAN.json` 존재 및 SHA-256: `80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313` (이전 `v1.5.2` 백업 누락 결함 해소)
- `<tmp_reinstall>/install/bin/metroflow plan validate` (`rc=0`): `version=1.5.3`, `status=ACTIVE_CONTRACT_VALIDATED`, `production_release_status=APPROVED`, `release_accepted=true`
- `<tmp_reinstall>/install/bin/metroflow-q14-release-gate --root <tmp_restore>/from_zip --require-approved` (`rc=0`): `status=APPROVED`, `candidate=de9a03b0fd1064d7e0221f046395eaeb704248a9d152490dc210d7d62bfe5f38`, `candidate_items=593`

## 2. Git 번들 백업 (`metroflow_q14.bundle`)

- 번들 SHA-256: `0216a65e1508c4f9d886555f66f76bf2f598443845d49dedc207cb9cbb6eb036` (`P02` 시점 `POST=8da100747090195aa954c267a14b0ab7c6813597` 포함)
- `git bundle verify`: OK
- 새 경로 클론 후 확인한 참조:
  - `refs/tags/v1.5.3^{commit}` = `aa040e1f1f1ed56d0d20d559c25b12f7802604a8`
  - `refs/remotes/origin/main` (번들에서 명시 fetch `refs/remotes/origin/main:refs/remotes/bundle_origin/main`) = `aa040e1f1f1ed56d0d20d559c25b12f7802604a8`
  - `refs/remotes/origin/research/metroflow-q14-v153` = `41d090980184d46a2b5d4cb9f175ae6918ec7d18`
  - `refs/heads/research/metroflow-q14-publication-evidence` = `8da100747090195aa954c267a14b0ab7c6813597`
- `git clone <bundle>`이 번들 내부 `refs/remotes/origin/*`를 자동 복제하지 않으므로 `refs/remotes/origin/main`은 `git fetch <bundle> refs/remotes/origin/main:refs/remotes/bundle_origin/main`으로 확인했으며, `refs/tags/v1.5.3^{commit}`와 정확히 일치했다.
- `docs/v1/PLAN.json` SHA-256: `80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313`
- `metroflow plan validate` (`rc=0`): `APPROVED`, `release_accepted=true`, `version=1.5.3`
- `metroflow-q14-release-gate --root <tmp_restore>/from_bundle --require-approved` (`rc=0`): `APPROVED`, `candidate_items=593`

## 3. 후속 최종 백업 갱신

- `P03/1` 커밋 및 원격 푸시 직후 `latest.zip`과 `metroflow_q14.bundle`을 최종 `POST` 커밋 기준으로 1회 갱신하고 `zipfile.testzip()`, `docs/v1/PLAN.json` 및 `P03/1/report.md` 포함 여부, 비-`.git` 복원 게이트를 재확인한다(자기참조 해시 순환을 피하기 위해 최종 백업 해시는 마감 보고에 기록).
