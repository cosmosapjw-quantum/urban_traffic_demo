# C06 1 PASS

`q17_perf::verify_perf_file_q17`에 다중 `lanes` 직접 재집계 지원을 추가하고, `env -i PATH=/nonexistent` 무-Python 환경에서 실제 `results/q16_release/C10/4/profile.json`을 재검산해 총 16회(채택 14, 폐기 2), `coarse`(`B/A=0.9655`, `P/A=0.8918`), `fine`(`B/A=0.9959`, `P/A=0.8765`), `a_eq_b_state_parity=true`, `python_used=false`를 재현했다. `d07_*` 10/10 및 `q16_c06_rust_profiler` 3/3 모두 통과했다.

Q17-PARENTS R10@1@1362f459c292e82db394d3d6f407638cbb620ef2b7aa7a961721c8f558ff8a69
Q17-AUDIT d4fc8d5e1370633300601f3acb8249a97e9d059534b66373aca132b1836063a6
Q17-FILES ef53b6cc313b878deb7daf00f0f214160c29ea1b2d932b5af6919b4babbb2fc5
