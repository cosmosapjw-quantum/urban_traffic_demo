# C09 5 PASS

- 선행: `C02/1`, `C05/1`, `C06/1`, `C08/1` (`C02@1@cb132a3808ac293041738921b0666be0e2a245bb6320988ad8bcf7709cda9f36,C05@1@4b0118a92566e915050248c66e798785f75c810a22381192c71432fb339642f4,C06@1@609883b81c9aec366f2f1466511928ffe0c95b8555cc0cfbfc945dbd065620c3,C08@1@fc678f4d708523d301ce35b9608871f95eca4e74585fa802694a6dc164199011`).
- `C09/4 REOPEN` 최소 3파일 수정(`64d5e90af9c7d82bd15753bf9837bb323c9fff84`) 반영:
  1. `crates/metroflow-control/tests/q15_c09_reuse_falsify.rs`: `valid_day()` fixture를 Q16 `A07` 스키마로 갱신(검증 완화 없음).
  2. `crates/metroflow-control/src/q15_gate.rs`: `SUPERSEDED_Q15_SOURCES`에 `crates/metroflow-control/tests/q15_c09_reuse_falsify.rs` 1행 추가.
  3. `crates/metroflow-control/tests/q16_c09_release_gate.rs`: 비활성 `C09/1` 하드코딩 제거 및 `events.tsv` 활성 `C09` 시도 동적 조회.
- 정규 stripped RC 재빌드(POSIX `tmpfs` 패키징, `27`항목, `installed.sha256` `5ecec4feb2735959b436854ff255d757a887517fb1c9754f5d15c5a9905ae78a`, `cli.tar.zst` `e6b6b35ef93089b1e3041834e75a2884e1c143785780ae6c85a43daf62154417`, `python-frontend.tar.zst` `8580e38d48c9c69696f84730fdb0d8f8a592cb41e434c2bf53647ad21ba843fa`, `bin/metroflow` `8cb51a98a5a51f7e3baba7620b75b0976af19235346c2ae5c26ff0b8a0525de8`):
  - `metroflow-rust` 4종 바이트 불변 확인(`metroflow-qim-run` `569999c5...`, `metroflow-morph-city` `4fb3e74e...`, `metroflow-qim-luti-step` `d7bf4c2e...`, `_metroflow_rust.so` `7a3b139a...`).
  - `product-integration` 재실행(10개 솔버 씰 재사용 + 신규 `bin/metroflow` 공간/재생/프런트엔드 감사, `spatial.json`/`temporal.json` 해시 불변 `5c040e1e...`/`d1b06d9d...`) 및 Campaign 6 `live_replay` 전건 재실행 통과(`c120`, `c26400`, `TRIP-CSV`, `HTML` 2단계·적중·거부 `BAD_RC=2 SIMUL_RC=2`).
  - `service.tsv`(`c96587233ef81ed3e14ad8c1f12ef988bc889cc69ce9bb6497b66c47a0a158db`, producer=1/verifier=5) 및 `policy.tsv`(`2c97072d597839d4e55ab437470b073621f3d33d1cc5bfcd9638d639743050bc`, producer=1/verifier=5)는 동일 솔버 `569999c5...` 출력을 그대로 검증 결속하고, `rc_inputs.json`(`f77b0f4dfb9fa249cfce498515533f9d7aec3ea190e2a688895d9727e7460245`), `city_matrix.json`(`04f35afc40070839bf69a74c06d4b40ffd7e8f783e7475470dc75ce32ae6279b`), `integrated.json`(`e2a8b2edf86b36c16bbf839a34ba70f0af6b845df453ce9dfee8983e3793366b`)은 Attempt 5에서 재산출함.
- `audit.tsv`(`df4b6964f7bc5e34e79b5c4768e88d7aa60d89de4eb10846aa4806875f771e62`). 본 커밋 이후 제품 및 테스트 코드는 `P03`까지 동결된다.

Q16-PARENTS C02@1@cb132a3808ac293041738921b0666be0e2a245bb6320988ad8bcf7709cda9f36,C05@1@4b0118a92566e915050248c66e798785f75c810a22381192c71432fb339642f4,C06@1@609883b81c9aec366f2f1466511928ffe0c95b8555cc0cfbfc945dbd065620c3,C08@1@fc678f4d708523d301ce35b9608871f95eca4e74585fa802694a6dc164199011
Q16-AUDIT df4b6964f7bc5e34e79b5c4768e88d7aa60d89de4eb10846aa4806875f771e62
