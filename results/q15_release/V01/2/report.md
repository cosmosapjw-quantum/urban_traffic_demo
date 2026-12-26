# V01 2 PASS

- 선행: `C10 2 PASS`(`d52e2fd15036b2e64419f7874484579ad95c77bab98d4a0a84719588b8824bee`, 후보 `b20b7eeeecc5`, `candidate.sha256=8d3dd5670300a0dc3a7186769be6a6e17f173c3d90d421cbf004b8f10e2704d5`).
- 산출물: `build.json`(`feac7a34d18b227e3247b3cb61f4a4a70f9ce9b6ed28ad7b4d450b39b38276af`), `zip_restore.json`(`c3c7f7a6a02612e9a9cc513fc3c5e37f0f3ac080efa7887030fa0b5cee53ae7a`), `audit.tsv`(`ea5dddb0f6330508b36750d371fcd032230cf5e3aebb6a6826adbd95e66d50ee`).
- 깨끗한 `git archive` 빌드 및 전체 시험(`V01/1` 유일 실패였던 `q13_budget` 수정 검증 완료):
  - `rust_workspace_debug`: `passed=1415, failed=0, ignored=22`
  - `rust_workspace_release`: `passed=1415, failed=0, ignored=22`
  - `atlas_fabric_prod_release`: `passed=13, failed=0`
  - Lean 4: 5개 모듈 빌드 + 5개 `leanchecker` + 5개 `*CheckAxioms.lean` (`total_theorems=57, sorry_count=0, standard_axioms_only=true`).
  - Python: `frontend/tests` `ran=45, failed=0, skipped=3`, `dedup_pytest=.....                                                                    [100%]
5 passed in 5.79s`.
- 24항목 배포 묶음 및 빈 `HOME` 격리 설치:
  - `metroflow-v1.5.4-x86_64-linux-cli.tar.zst` (`7484022 B`, `5f45a539670544b69900bf161aa9c47f407d3cbf9412469184cfbfbba17fd387`)
  - `metroflow-v1.5.4-x86_64-linux-python-frontend.tar.zst` (`1587867 B`, `89372b836a27440c0d0100c2bdae16fb8370b1680bd50182016b00766e49d7fc`)
  - `installed.sha256` (`24` entries, `f001febd4c41afe063d83f51b911dee37a9de53ffd3eec06a9ae7b3a9016896c`)
  - `pip install --no-cache-dir`, `-IB` 격리 `_metroflow_rust` 임포트, `plan validate`, `metroflow q15`, `diamond9` 7200s ON/OFF(`off_json=de367c6c976a`, `on_json=1a2cf03ec9f4`) 모두 통과.
- Headless Chrome 4뷰포트(`1280x720`, `1920x1080`, `2560x1440`, `390x844`) × 2화면 × 3프레임(`0,47,95`): `console_errors=0, uncaught_exceptions=0, nan_or_undefined_tokens=false, horizontal_overflow_any_viewport=false`, 4개 PNG 스크린샷 직접 육안 검수 완료(잘림·오버플로 없음).
- 복원 리허설(`zip_restore.json`): Git bundle(`verify`, `fsck --full`, `check`, `q15`), 합성 소규모 저장소 `ZIP-LINK`, 전체 트리 `C10/2` HEAD `ZIP-LINK`(`/usr/bin/unzip`, `tracked=13999, sym=6, exec=102, extra=0, missing=0, mismatches=0, ww=0, restored_q15=true`).

Q15-AUDIT ea5dddb0f6330508b36750d371fcd032230cf5e3aebb6a6826adbd95e66d50ee
