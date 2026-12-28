# C10 1 PASS

동결된 RC 실행기(`01d60b56...`, `installed.sha256=7048b41e27259198fefbd8dd0e06b6526e6c9b0862635258acdf24d55f12000a`)와 기준 `v1.5.5`(`569999c5...`)를 `PATH=/nonexistent` 환경에서 `coarse`(`connected`)·`fine`(`fine-standard`) `ABBAAB+6P`로 비교했다.

- `coarse`: 7/7 채택, 폐기 0, `A==B` 완전 동치, `median A=330.307s`, `B=332.576s` (`B/A=1.0069`), `P=309.659s` (`P/A=0.9375`), `min_idle=0.9106`, `max_rss=169.0 MB`.
- `fine`: 7/7 채택, 폐기 0, `A==B` 완전 동치, `median A=381.390s`, `B=398.881s` (`B/A=1.0459`), `P=354.594s` (`P/A=0.9297`), `min_idle=0.8007`, `max_rss=178.8 MB`.
- `replay-bench`(신규 계산 vs 캐시 검증 분리): `120s` 신규 `3.197s` / 적중 `0.037s`, `26400s` 신규 `21.242s` / 적중 `0.027s`.
- 전 14개 채택 실행 `day.json` 순수 Rust `qim-ledger` 검증 통과, `6P` `on_road_end=0`, `pending_entry_end=0`, `active_holds_end=0`, 빌드 경로 유출 0건.
- 비순환 `artifacts/q17_release/candidate.sha256`(`291`개 항목, `sha256=d074fe9e221ce01cb9a9a54e101afb5670fda216f57b97a91b3f0fcd898873ff`) 봉인 및 `docs/qim/PLAN.json` `1.5.6 CANDIDATE_READY`(`release_accepted=false`) 전환 완료.

Q17-PARENTS C09@1@f9cb3224a28b3b3dd0dba2da5f4e9f74827dbb9f23bb5e1eb92bc40c3142deb9
Q17-AUDIT acdd50f8c381707dc6d07ed0e20dc5686f47e22ed0307f51c42711727df905bb
Q17-FILES 901579952675ee70fd14fb1f533b5dd012a06e46d3a3158f800d4ba9db730646
