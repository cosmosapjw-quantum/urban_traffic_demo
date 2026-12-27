# B02 1 PASS

- 격리 `v1.5.4` 환경에서 `A01`, `A03`, `A04`, `A05`, `A07`, `A08` 전건 정상 대조·결함 재현 및 정적 인벤토리를 완료했다.
- `A01`: `q15_seal::sidecar_content_change`(debug/release)에서 `mm` 누락 시 변조 수용 확인; 보관 `Q15 C09` `71`개 확인서·`176`개 출력 검증 완료 및 `mm` 누락 `8`건 전수 식별(`historical_seals.tsv`). `cities::city_repeats` 3도시 반복·재개 일치.
- `A03`: 직접 `--render-html`(미지원 `--pending-html` 생략) 1회차 `rc=0`(HTML 누락), 2회차 `rc=2`(`CACHE-SET missing=["view.html"]`).
- `A04`: `duplicate_digest`, `raw_balance`, `raw_fraction` debug/release 전건 오수용(`rc=0`).
- `A05`: `Q09 closure0` `120 s` 정상 `28,614`줄 → `day.json` 중복 키 + 1줄 절단 + 재봉인 후 새 경로 적중 `rc=0`, `reused=true`, `1`줄 출력.
- `A07`: `diamond9` `7,200 s` 정상 `rc=0`, `completed[0]=999` 거부 `rc=2`, 그러나 `modes_all_car`·`last_mass_12345`·`empty_stuck_census` 모두 `rc=0` 오수용.
- `A08`: `run_c10_profile.py`(`4e890f59...`) 정적 감사(미실행) — `/proc/stat` `guest` 중복 계상 위험(75행), 유휴율·채택·중앙값·비율·상태 대조 Python 잔류 확인.
- 산출물: `io_baseline.tsv`, `historical_seals.tsv`, `timing_inventory.json`, `A01.json`, `A03.json`, `A04.json`, `A05.json`, `A07.json`, `A08.json`, `NODE.json`, `audit.tsv`.

Q16-PARENTS B00@1@d3347b4bc685b25ba0d1a048c18c086dc3b5b814ff2c6ad7982941a74d2301c5
Q16-AUDIT 677d6097136f8733ca30f60fd8c8c457bd3ccb48bb3c9cf5f91632078222487a
