# C04 1 PASS

- `lib.rs`에 중첩·`\uXXXX` 이스케이프 포함 중복 JSON 키 거부 `DeserializeSeed`/`Visitor` 파서를 구현하고 `read_json` 및 HTML `#native-data` 파싱에 연결했다.
- `qim_exec_replay.rs`의 `required_spec_sidecars`로 `write_driver_seal`·`verify_driver_seal` 양쪽에서 `mm=<path>` 바이트·SHA-256 결속을 강제하고, `metroflow-q10-product-integration.rs`를 수정해 8건의 미결속 원인을 제거했다(`prior_8.tsv`에 기존 8건 보존·C09 재실행 예정 기록).
- `validate_trip_table_csv`를 신규 발행·캐시 적중 양쪽에 연결해 `Q09 closure0` `120 s` 정상 `28,614`줄(`2,643,252 B`) 적중 바이트 일치, 중복 키·유니코드 중복 키·1줄 절단·행 삭제·복제·순열·`route_costs` 하한 미달·마스크 폭 초과(모두 `index.json` 재봉인 포함) `rc=2` 거부, 스테이징 중단 복구를 확인했다.
- 선행 커밋: `45ffe8497cbc9a548656213ff2bb6a695312c2aa`, diff SHA-256: `0bacf4b809f6734806679e5d682950436a48174047203f71cf9fc5e1c247f855`.

Q16-PARENTS C03@1@f96a3b743b37f56b4fd860c1f17d3209b78566aa18643e78aa8945cea926c691
Q16-AUDIT 7069692c7723d06adc7b44b9b8f894033d334b49e88cc379e2d649fbbab65a41
