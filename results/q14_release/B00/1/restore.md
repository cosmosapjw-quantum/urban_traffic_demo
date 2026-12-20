# B00 1 v1.5.2 자산 및 Q13 백업 격리 복원 결과

## 1. 공식 v1.5.2 GitHub Release 자산 검증

- 대상: `v1.5.2` (tag object `51e9444b0e48068e103f24e14962b10748189fd7`, peeled commit `811cdae3f2084e044aea8110673efd529a2d2de2`, tree `ac0cb38658e8dcfb572ec09b43ec7c9783de51b2`).
- 격리 작업 위치: `$EXT_WORK/work/b00_restore_test/v152_assets`.
- `sha256sum --strict -c SHA256SUMS`: 6개 자산 전원 일치 (`OK`).
  - `installed.sha256`: `165b4f1f019d1b034f67089ff76bca2b51997507bd8f7e08a9c865c22a004fdb`
  - `metroflow-v1.5.2-x86_64-linux-cli.tar.zst`: `a00254ffa89a0b05f5f19a98221c8b362952f7d88f81a84ff0f5a555bba9e2e5`
  - `metroflow-v1.5.2-x86_64-linux-python-frontend.tar.zst`: `e321c0acd2343977fcb87e8772f6ff6691c8fab024da3da57621ceffde9d62c7`
  - `Q13_RELEASE_MANIFEST.json`: `d82bdaae2f6593a0a0afa99b9a977ecde7a306dee445b87d4ba3ef5021c4580b`
  - `RELEASE_NOTES_v1.5.2_KO.md`: `185b49c1c2e76649165d58e56c40428038b9357f764df6045f20a64928ace510`
  - `SHA256SUMS`: `8260659519abd075c3ca7e4d29b08689507ebdd4f56b1c04eeabd46ad5f99fc7`

## 2. Q13 부분 ZIP 단독 복원 실패 재현

- 백업: `$BACKUP_ROOT/metroflow-q13-patch/latest.zip` (`b81fa8ab00599274af6a59b85db41bc3c20c4b5b01141f22e1ebb6ded91a21a5`).
- 격리 압축 해제(`zip_only/`) 후 `v1.5.2` `metroflow plan validate --root zip_only` 실행 결과:
  - 종료 코드: `2` (실패)
  - 오류: `docs/v1/PLAN.json: No such file or directory (os error 2)`
- 판정: 이전 부분 ZIP 단독으로는 독립 복원 불가능(Q14 최종 백업에서는 `docs/v1/PLAN.json` 등 필수 계획·원본 파일을 명시적으로 포함하고 격리 재검증한다).

## 3. 정확한 Git 트리(`811cdae3`) + v1.5.2 바이너리 조합 복원 검증

- `811cdae3f2084e044aea8110673efd529a2d2de2`의 필요한 소스/증거 파일과 `v1.5.2` 바이너리를 `$EXT_WORK/work/b00_restore_test/combined`로 격리 복원했다.
- `bin_v152/bin/metroflow plan validate --root combined`:
  - `status`: `"ACTIVE_CONTRACT_VALIDATED"`
  - `version`: `"1.5.2"`
  - `acceptance_status`: `"FAILED"` (초기 8시간 Coastal 실패 보존)
  - `amended_acceptance_status`: `"VERIFIED_SCOPED"` (12시간 Coastal 개정)
  - `production_release_status`: `"APPROVED"`, `release_accepted`: `true`
  - `original_v03`: `"SUPERSEDED_HISTORICAL_BLOCKED"`, `historical_full_days`: `"0/9"`, `historical_refinements`: `"0/3"`
- `bin_v152/bin/metroflow-q13-release-gate --root combined --require-approved`:
  - 종료 코드: `0`
  - `candidate`: `"0e8423a50528e19e27a4820d70ebabb43cf8544db0a7f00f8c71041ba604de03"`
  - `nodes`: `25`, `paired_rows`: `400582`, `status`: `"APPROVED"`, `release_accepted`: `true`
- Q13 Git 번들 (`urban_traffic_demo_q13_b00_7fc4e451556d_0dfbe197f8d1.bundle`, SHA-256 `0d8847cd1d6bf9cb4822710d6f98c7d5bdc8a93929ae135133bc7e6684f497d6`): `git bundle verify` 통과(`okay`).
- 임시 `zip_only/` 및 `combined/` 디렉터리는 검증 기록 확보 후 정리하고, `v152_assets/` 및 `bin_v152/`는 `V03` 롤백 연습을 위해 유지한다.
