# Native OD contrast

The existing Python OD comparison delegates to the Rust trip-report executable. Each CSV uses the existing reused-record parser. The native consumer reduces each completed car trip immediately into its origin-destination count, compensated travel seconds and original-route affected bit. Two arm parses can run independently on Rayon workers. The common-origin/destination comparison, rank order, 1e-9 second thresholds and weighted mean use the same definitions as the historical Python script; run names must differ. The result concerns completed trips in common OD groups, with the alternative arm's trip weights.

Actual archived routing exp4 pairs A→C, B→C and C→D2 at 5 s produced exact semantic JSON equality, and printed tables were compared bytewise. Native one/two-worker JSON also compared bytewise. Observed (one timed process per arm, shared host, launch and display included):

| pair | original Python wall s / peak KiB | native + Python display wall s / peak KiB |
|---|---:|---:|
| A→C | 0.81 / 38340 | 0.09 / 13332 |
| B→C | 0.79 / 37964 | 0.05 / 13272 |
| C→D2 | 1.02 / 36696 | 0.09 / 13352 |

The raw comparison output and executable are in the primary round raw archive under od/. Unit test covers weighted worsening/better counts and empty support. These numbers measure archival observer computation, independent of simulation latency.
