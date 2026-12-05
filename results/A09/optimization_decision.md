# A09 — frozen-snapshot route-query batch

VERIFIED_SCOPED. The 80 registered invocations comprise 20 warmups and 60 measurements. Every invocation passed its process caps. The ordered path, cost bits, guard result and failure flag form one SHA-256 digest per workload, equal in all 40 configurations/replicates for that workload. Native Rust executes the frozen search and guard used by the adaptive city router. The microbenchmark uses 2,048 immutable, indexed query contexts repeated four times. Warm inputs preload exactly one quarter. The optimized configuration groups identical contexts within this snapshot, assigns disjoint scratch state per worker and reads results in original query order. The allocator counter includes instrumentation and retained readout work. The default city path stays scalar: the measured extent of key reuse in these constructed batches has not been demonstrated for online sequential city queries.

Median of three measured invocations. Kernel elapsed includes ordered readout; process wall includes input parsing, initialization and warming. Speedup is median scalar kernel time divided by the current kernel time.

| Workload | Cache | Path | Threads | Kernel ms | Process s | Kernel speedup |
|---|---|---|---:|---:|---:|---:|
| FAILED_SEARCH_HEAVY | COLD | SCALAR | 1 | 18.73 | 0.04 | 1.0 |
| FAILED_SEARCH_HEAVY | COLD | OPTIMIZED | 1 | 5.47 | 0.03 | 3.43 |
| FAILED_SEARCH_HEAVY | COLD | OPTIMIZED | 2 | 3.25 | 0.03 | 5.76 |
| FAILED_SEARCH_HEAVY | COLD | OPTIMIZED | 4 | 2.41 | 0.03 | 7.78 |
| FAILED_SEARCH_HEAVY | COLD | OPTIMIZED | 8 | 1.71 | 0.03 | 10.96 |
| FAILED_SEARCH_HEAVY | WARM | SCALAR | 1 | 2.06 | 0.03 | 1.0 |
| FAILED_SEARCH_HEAVY | WARM | OPTIMIZED | 1 | 1.04 | 0.03 | 1.98 |
| FAILED_SEARCH_HEAVY | WARM | OPTIMIZED | 2 | 0.87 | 0.03 | 2.39 |
| FAILED_SEARCH_HEAVY | WARM | OPTIMIZED | 4 | 0.84 | 0.03 | 2.46 |
| FAILED_SEARCH_HEAVY | WARM | OPTIMIZED | 8 | 0.87 | 0.03 | 2.38 |
| NORMAL | COLD | SCALAR | 1 | 71.8 | 0.1 | 1.0 |
| NORMAL | COLD | OPTIMIZED | 1 | 19.01 | 0.04 | 3.78 |
| NORMAL | COLD | OPTIMIZED | 2 | 11.26 | 0.04 | 6.38 |
| NORMAL | COLD | OPTIMIZED | 4 | 8.31 | 0.06 | 8.64 |
| NORMAL | COLD | OPTIMIZED | 8 | 5.53 | 0.03 | 12.99 |
| NORMAL | WARM | SCALAR | 1 | 52.76 | 0.08 | 1.0 |
| NORMAL | WARM | OPTIMIZED | 1 | 15.36 | 0.05 | 3.44 |
| NORMAL | WARM | OPTIMIZED | 2 | 8.59 | 0.04 | 6.15 |
| NORMAL | WARM | OPTIMIZED | 4 | 6.83 | 0.04 | 7.73 |
| NORMAL | WARM | OPTIMIZED | 8 | 4.69 | 0.03 | 11.26 |
