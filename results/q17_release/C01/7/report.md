# C01 7 PASS

Replaced git-archive staging in crates/metroflow-control/tests/q17_v02_regressions.rs with pure-Rust copy/hardlink staging (zero git calls) and reset staged PLAN.json to CANDIDATE_READY + truncated events.tsv after last C10 PASS. Verified 6/6 in both WT and .git-less cleanroom. All 30 RC entries byte-identical (3aafd829...).

Q17-PARENTS R10@1@1362f459c292e82db394d3d6f407638cbb620ef2b7aa7a961721c8f558ff8a69
Q17-AUDIT 81988a9aaa46d2bb4af523796d01f80280ce4933107e8f680e066a869f8683e1
Q17-FILES 00e535bd727bdfdefe82c810e4336155ac3b8fb6f35242953aaed0a2b1f7ecd4
