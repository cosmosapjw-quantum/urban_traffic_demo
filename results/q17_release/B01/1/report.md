# B01 1 PASS

## 질문
문서의 `PASS`가 잘못된 승인과 섞이거나, 의도하지 않은 선행 오류가 목표 거부로 집계되는가?

## 방법 및 관측
- 격리 `v1.5.5` 사본에서 정상 대조(`--require-approved`)는 `rc=0 APPROVED` (`199` 항목).
- **D01 재현**: `V02/2/mutations.tsv`의 `36`개 `PASS` 전부를 `FAIL`로 변경(`rc=0 APPROVED`), `1`개 행만 `FAIL`로 변경(`rc=0 APPROVED`). 반면 `C08/1/coarse_branches.tsv` 개행 추가는 `rc=1 changed Q16 evidence SHA-256`으로 거절됨. `approval.json`의 `installed_sha256` 변경은 `rc=1 PLAN diverged`로 거절됨. 원상 복구 후 `rc=0` 회복.
- **D08 재현**: Q16 `V02/2/mutations.tsv`에서 `M26`–`M30`의 `expected_substr`이 모두 공란임 확인. `diamond9` 7,200초(`3600,7200`)에서 `M32`(`completed[0]=999`)는 `2`시각 요청 시 `vehicles.completed[0] 999 > ledger[0][1] exited 8`에 도달하나 `3`시각(`1800,3600,7200`) 요청 시 선행 `RESTART-TIME mismatch`에 가려짐. `M33`(마지막 `stuck_census` 삭제)은 `qim-ledger`에서 `digest[1] missing stuck_census`가 `RESTART-TIME`보다 먼저 검사됨.

## 잔여 한계 및 다음 행동
- `R01`에서 외부 루트·잎 의미 닫힘과 오류 사유 스키마를 정식화하고 `C01`에서 Rust 검증기를 구현한다.

Q17-PARENTS B00@1@49b54c50e65463f37b0c01b07dc1050817e1ade64bc37e4d9f5e2d813cea488d
Q17-AUDIT c18150498a7061893ffd36f25a5c9166001a789d74c3c1ab2b40a9574154b86b
Q17-FILES 319a87dfec1e0a19ec6fbe750dde39481e468ba2aefae6f2190491b9d1124084
