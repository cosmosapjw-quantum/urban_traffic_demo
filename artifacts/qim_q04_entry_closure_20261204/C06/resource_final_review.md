# Independent final resource-accounting source review

Status: SOURCE_REVIEW_CLOSED; corrected central tests and release logs independently read back. This is not a final physical campaign/resource-census verdict.

Reviewed source: `/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_completion.rs`.
SHA-256: `ddb780797f42ab3941f9fee0199d2f485a9d31cef9d29ec0c88139c8886d91ef` (unchanged at review completion and this persistence).
Reviewer: `/root/blocker_diagnosis`. No production edits, builds, test execution, Git mutations, or physics launches by the reviewer.

## Findings resolved

1. The original aggregate joined only the three full-day repetitions for each final subject to the resource census. Intermediate trajectories, refinements, restarts, induced-effect reruns, and the full slow restart could escape that membership check. `modern_consumed_executions` now explicitly enumerates every audited job epoch, authenticates direct/reused execution origins, includes the frontier and all verification consumers, and `join_consumed_executions` binds canonical path, raw SHA, complete execution record, and PID/start identity to the actual census.
2. The old general walker skipped symlinks, including unreferenced failed execution/rusage evidence or whole evidence directories. The resource-specific walker now rejects those links. Known ordinary launcher symlinks remain allowed only when their target is an executable regular file. This also closes failed-trial omissions that no positive scientific consumer would reference.
3. Missing-output failure formerly required nonempty engine stderr. A bounded SIGTERM can leave empty stderr while GNU time preserves the termination and CPU/RSS. `failed_child_evidence` now accepts that authenticated alternative without changing failed-status, wall, RSS, or successful-output requirements.
4. Canonical file membership preserves identical execution-file and rusage copies, while deduplicating actual processes by PID/start with exact raw-file and typed-record equality. Reuse/copies do not create additional independent physical processes.

No further concrete physical-resource accounting acceptance hole was found in the final source. The added checks implement the existing resource scope and do not alter scientific inequalities or numerical tolerances.

## Existing resource evidence and claim limits

V1 Valley's own completed day reports wall345.201826079s and RSS655634432B; GNU-time maxRSS is also655634432B. Its missing external receipt is represented honestly: no exact PID/start is invented, and the observed parent's complete lifetime2128.0519275188562s is used as a conservative upper bound.

V1 River retains signal15 in GNU time, the actual time/timeout/prlimit chain, process parentage and kernel status. GNU-time RSS3388538880B equals VmHWM; VmPeak3540676608B is below8GiB; Threads=1. Its recorded conservative wall upper is380.9820402908372s. A read-only same-host crosscheck using /proc/stat btime1796201762 and CLK_TCK100 with the pinned UTC/start_ticks gives2128.052075s and380.982075s including the recorded+2s margin; differences from the recorded bounds are below0.2ms. These are conservative historical bounds, not fabricated exact execution receipts.

C01 RED is genuinely pre-simulation. At historical HEAD1494306f41ff97a7d9a724789f0cb6aeb5807722, metroflow-qim-run.rs reads the manifest then calls run_qim_native; v1_qim_engine.rs parses configuration at2355 and returns the recorded error at362 before build_native_input2378 and QimEngine::new2381. Count it as one native rejection and zero physical simulations. Its measured wall is0.06002845399780199s. Historical RSS/address-space measurements are absent and remain absent; this review does not convert them into measured limits or certify an unqualified all-native-launch RSS claim.

Modern physical wall measurement starts only after obtaining the shared two-slot Linux flock lease. Queue waiting is separate. All participating physics paths use the same RAW lock namespace; census interval and same-slot overlap tests cover the actual recorded children. The new consumer join extends coverage to trajectory, replay, refinement, save/resume, effects, frontier, and slow-restart physics. Duplicate/reused days are counted once.

## Central verification independently read back

- Corrected central test3:143 passed,0 failed,1 helper intentionally ignored as a direct invocation; exit0. The helper is exercised by active process tests.
- Corrected release3: completed release build; exit0.
- Read the actual relevant test result lines, including external/omitted/swapped execution rejection, copy-positive counting, hidden failed symlink rejection, launcher-positive handling, empty-stderr signal evidence, overlap bounds, and queue/child-wall distinction.
- The reviewer did not execute these tests or rebuild. Log hashes and exact summary lines are in the companion JSON.

Final full-horizon scientific validation and quiescent actual resource census remain producer/aggregate execution obligations. The source review and central test evidence do not assert that those pending physical obligations passed.
