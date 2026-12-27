# B01 1 PASS

- 격리 `v1.5.4`(`0486d21f...`)에서 컴파일 실패 없이 `q14_review` debug/release 각 `7/7 PASS`, `q15_extra` debug/release 각 `7 PASS, 6 FAIL`(`rc=101`)을 재현했다.
- `A06`: `missing_windows`(`q10_theory.rs:260:41` panic)·`missing_bins`(`q10_theory.rs:269:24` panic), `Compiled` 경로는 둘 다 `Err` 반환.
- `A02`: `unbounded_restart` 메모리 재개는 `Ok((Exact, 1e308))`, JSON은 `upper_s`/`replay_cost_s`가 `null`로 직렬화돼 `invalid type: null, expected f64`(col 309)로 복원 실패.
- `A04` 3건(`duplicate_digest`, `raw_balance`, `raw_fraction`)도 두 프로필 모두 `exit status: 0` 오수용 확인(`B02` 교차 참조).
- 산출물: `graph_baseline.tsv`, `restart_baseline.json`, `A02.json`, `A06.json`, `NODE.json`, `audit.tsv`.

Q16-PARENTS B00@1@d3347b4bc685b25ba0d1a048c18c086dc3b5b814ff2c6ad7982941a74d2301c5
Q16-AUDIT 7d9a6d76a5ac71cc7dc7cf47cbe014ab1639e8a49b8514f24f574c6ca97f1f13
