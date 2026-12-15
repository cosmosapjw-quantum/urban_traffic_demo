# C9 — independent implementation review

## Disposition and scope

**ACCEPTED WITH ONE RESOLVED FINDING.** No blocking implementation defect remains identified in this bounded review. This accepts the reviewed implementation and its finite evidence; it does not complete E1, change an AKM4 node, establish actual transport completion, or relax an original gate.

Reviewer: service_proof_review, independent of the two implementation authors. The source pass began at C5 `d9ecbb2524c570b38ac783211a287a7e22bbf006` over baseline `917250eddca6b6fd99abd7625e609525dabaed86`. The complete original 1,749-line K06 module, complete affine module, archived 195-line Python oracle, relevant midpoint event/commit/observer functions, CLI/library wiring, R5, R9 and C4 were read. Repair diffs and parent-produced C6/C7/C8 evidence completed this same review.

The reviewer ran no Cargo command, solver, scientific audit CLI, oracle or benchmark, and changed no production source. Only this report was written during C9. Results below were executed by the parent and checked against retained outputs.

`skill_context_used`: physmath-research-loop v1.3.0, `POLICY_INTEGRATION.md` and `CODING_LOOP.md` C9 guidance already read in this session; existing R5/R6 proofs reused. One selected implementation review and one concrete finding-resolution path; no recursive audit.

## C9-01 — incomplete target claims and provenance validation

**Classification:** blocking implementation/provenance defect at C5. **Final status: RESOLVED.**

At C5, `k06_receipt_audit.rs::run` (especially lines 1395–1427) checked major arrays and the historical receipt but omitted normative top-level claims. `audit_arm` omitted arm summaries, some receipt/freight summaries and complete cargo row field domains. The target itself supplied `original_registry_sha256`; checking agreement with six target registries did not establish independent ancestry. This contradicted R9's complete-content validation contract.

The reviewer identified the omission from source. The parent independently reproduced three failures through `C06_corruption.rs` against the C5 release binary:

| Mutation | C5 actual result | Final actual result |
|---|---|---|
| Set top-level `release_accepted=true` | Exit 0, incorrectly accepted | Exit 1, matrix-header release error |
| Replace root source SHA by zeroes | Exit 0, incorrectly accepted | Exit 1, matrix-header source error |
| Add phantom loaded run and arrival tick to unselected cargo | Exit 0, incorrectly accepted | Exit 1, unselected-row field-domain error |

`C06_header_red/RESULT.json` reports three erroneous acceptances; `C06_header_green/RESULT.json` reports zero. Raw mutated inputs/stdout/stderr are retained. The coordinated ancestry rewrite plus valid rehashing is covered by a new unit test; it was not one of the three external pre-repair runs.

The repair closes exact root/arm/receipt/freight-summary/selected-row/unselected-row field domains of 20/4/11/8/7/4 keys. Every known field is independently reconstructed/compared or checked against pinned evidence. Registry nested types retain unknown-field rejection and exact structural comparisons. `trusted_original_registry` reconstructs the original identity without reading target ancestry, using manifest corridor runs, manifest arc-order binary64 sums, and pinned G06 route identity checks. No production timetable/source constructor is imported.

The first repair wrongly substituted archived G06 nominal-cost totals for K06 hash inputs. Source SHA `8b7aae80c1d2a9851456bf6ddf6ad6b246fb27ed1116babffe4da76c01987310` produced 230 passing and six failing headless tests. Its digest was `a01370c0108e763f6a7b0adebaf63cb97438ded4207813a587b59435aa142e15` instead of the unchanged expected `037abbd31863880f986674d86fcc3c0ee0433e3e118152d158d5bc7ac4910720`. The negative evidence is `C06_HEADLESS_REPAIR_INITIAL.log.gz`; no recoverable snapshot of that failed source is claimed.

The final correction preserves the original manifest → ordered binary64 sum → JSON hash operation. This identity-only sum is separate from directed interval route-threshold checks. Neither digest expectation nor a threshold was loosened. Final source SHA `7e3d117caa4307ef5465b787f991fd91b50f78feba855619388fbd3c33d87136` passed focused tests, full headless tests, the three external rejection cases and valid frozen/oracle/frontend parity. The inspected final diff plus those observed executions close the finding. `C06_REPAIR.md` records the detailed provenance distinction and failed repair.

## Source conclusions

**K06 numeric domain and source order.** Checked arithmetic covers accumulated mass, capacities, clocks, sparse source IDs and allocation ledgers. Decimal conversion uses bounded checked u128 coefficient/scaling arithmetic and nonnegative division; arbitrary JSON-float/Python-decimal lexical equivalence is not claimed. `source_fold` preserves home/target/destination order, zero filtering, IDs `next_id+1` / `next_id+=3`, stationary offsets, native-access readiness and first-supported-departure ordering. All 153,036 candidates remain visited and only 36 selected cohorts are retained.

**SIMD and parallel execution.** AVX2 is selected through runtime detection after both multiplicands fit u32; four unsigned 32-by-32 products fit u64. Wider operands use checked scalar multiplication. Tail lanes are initialized to zero and only `0..chunk.len()` is folded, so padding cannot change visits, IDs, mass or order. The original scalar-tail wording was appropriately corrected instead of changing safe code. The observed 38,586 vector batches and zero scalar batches match this design. Six arm tasks share immutable context and are collected by indexed order. Allocation and fleet succession stay serial within each arm; there is no parallel floating reduction. Lookup-only hash maps/sets do not determine scientific serialization order.

**Paths, costs and JSON.** BFS and hub/freight selection preserve declared arc/turn and priority order. `Graph::cost` propagates outward bounds, rejects nonfinite overflow, and treats a straddling threshold as an error. It does not assume equality with Python's compensated sum or introduce tolerance slack. Independent Registry/Connection/Delay/Group/Fleet field declarations, preserved array order and frozen digest equality jointly cover serialization identity.

**E1 construction.** `lattice_full` uses global boundaries even after an off-grid event. `select_flow` chooses one actual full duration and one optional flow; `solve_affine` freezes both throughout localization and uses that selected duration as the polynomial denominator. Tests distinguish this from the wrong coarse denominator. Depth zero shares the old path. Derivative, midpoint family, event/commit predicates, midpoint scalar-root audit, cone/displacement/rank checks, raw observers and ordered RK4 reference remain unchanged.

The runtime gate is `600*d*2^B + 4*N + D_close + 1`, at most 2,457,634 steps in the admitted domain. The finite denominator/depth sets also bound diagnostic increments. Calendar boundaries 8, 12 and 35 seconds align with all lattices. The adjacent bracket remains an observed adjacent bracket, not a proof of global binary64 predicate monotonicity. Rejected depth attempts do not retain multiple flows; diagnostics are bounded counters/histograms. Fallback samples reject nonfinite states/differences and add no accuracy acceptance threshold.

**Frontend and wiring.** New commands are opt-in Rust CLI/library paths. The installed Python dispatcher forwards arguments/process status with no scientific fallback. This work does not establish that all historical/legacy Python computation has been migrated.

## Parent executions inspected

| Evidence | Actual result |
|---|---|
| C05 focused tests/build/feature contract | 5 K06 and 10 affine tests passed; release build and both new CLI contracts succeeded |
| First C6 repair | 230 passed, 6 failed; preserved identity failure |
| Final focused K06 repair | 8 passed, 0 failed, including coordinated ancestry rehash rejection |
| Final `C06_HEADLESS.log` | 236 passed, 0 failed; focused tests are included, not additional counts |
| `C06_CONTROL.log` | 14 unit + 12 integration tests passed |
| `C06_FRONTEND_TESTS.log` | 18 tests + 2 subtests passed |
| Final repair release/CLI | Build completed; all three original mutations rejected for intended field errors |
| `C06_VERIFY.json` | Full archived-Python semantic identity; six scalar/auto × 1/2/4-worker native byte identities; frontend/native byte identity; old finite K06 output unchanged |
| Replay evidence | Old affine matrix and new probe output unchanged after K06 repair |

The final independent C06 verifier imports no MetroFlow implementation and directly compares native coverage gram rows to captured oracle values: 234 decimals, 1,404 cargo-request equalities, 64 selected paths, 944 Python threshold decisions, 153,036 candidates and 36 retained cohorts. Native coverage separately records 472 cost decisions. Native/captured minimum margins are respectively 439.84441145751254 / 435.03422149580814 seconds; these use different enumerated domains. Complete receipt coverage includes 216 eligibility checks, 72 group cuts, 126 owner allocations, 1,404 cargo rows, 360 connections, 4,924 road arcs and 210 fleet successors. These are pinned-input checks, not universal floating-sum identities. This was scoped regression, not full CI; unrelated warnings remain.

## C7 finite scientific result

The final Rust summarizer explicitly checks the 6×5 original fixture, owner identities, denominators 4/8/16/64/256, identical ordered RK4 references, receipt step counts and per-arm bounds. All 30 arms executed. CDF passes 10/30 and raw rank 10/30, unchanged from B0; common-quarter diagnostic passes 30/30. p95 passes 25 arms and is undefined for five closed arms, with no failures or unmatched owners.

At d256 the four open-case p95 differences improve (microseconds): merge 2.026558→0.596046, diverge 0.298023→0.238419, mixed 1.728535→0.238419, reopening 0.834465→0.357628. All four still fail the strict CDF gate. This supports finite timing improvement without E1 closure.

Actual work: 515,070 steps = 512,072 affine + 2,998 fallback; 4,532 shortened steps and 530,847 build attempts. There are 413 fallback RK4 samples, with maximum normalized SI difference `4.555111846871185e-5`. This sampled maximum is not a global error bound, and shorter fallback intervals must not be described as fewer fallback steps.

## C8 performance and limits

The inspected Rust harnesses use fresh processes, five repeats per mode in rotating order, including startup, parsing, hashing, validation and output capture. Inputs and binaries are pinned. K06 reports 25 semantic matches and 20 native byte matches; E1 reports 15 matches to each method's own frozen output.

| K06 mode | Median wall ms | Median peak RSS KiB |
|---|---:|---:|
| Archived Python | 958.956271 | 98,752 |
| Scalar, 1 worker | 74.532949 | 19,320 |
| Auto, 1 worker | 74.552746 | 19,344 |
| Auto, 2 workers | 84.096534 | 19,856 |
| Auto, 4 workers | 78.648102 | 20,692 |

On this whole-audit workload, native scalar is approximately 12.87× faster and uses 80.44% less median peak RSS than the archived Python oracle. This supports the combined native-port/streaming result. It does not isolate a whole-process SIMD gain or demonstrate K06 parallel speedup: the one-worker modes are effectively equal here and two/four-worker medians are slower. `C08_AVX2.asm` contains `vpmuludq` and runtime counters establish vector execution; instruction presence alone is not a speedup.

| E1 mode | Median wall ms | Median peak RSS KiB |
|---|---:|---:|
| Old B0, 4 workers | 422.658684 | 69,532 |
| Refined B4, 1 worker | 714.022297 | 58,740 |
| Refined B4, 4 workers | 433.953702 | 69,900 |

Refined B4 has an observed approximately 1.65× four-worker versus one-worker gain with identical refined output. B4/four-worker costs about 2.67% more median time than B0/four-worker, with distinct trajectories and additional diagnostics. Neither comparison establishes city/full-day throughput or general scaling.

## Exact identities and source citations

Repository: `/home/cosmosapjw/metroflow_akm4_execution_20261130`. A denotes `artifacts/akm4_e1_fallback_native_20261201/`. Function names above identify the reviewed operations; these SHA256 values pin their contents.

| Source/evidence | SHA256 |
|---|---|
| `crates/metroflow-headless/src/k06_receipt_audit.rs` final | `7e3d117caa4307ef5465b787f991fd91b50f78feba855619388fbd3c33d87136` |
| Same source at C5 | `ce1098aa9ac22a94a3cbfbde9b2ad140e369d2f291651633f3ddcd41f53aef9c` |
| `crates/metroflow-headless/src/akm4_footprint/midpoint/affine.rs` | `43ad3abf14ce1376144356ace0b0e83d6d9bfff6cf2fecc70328e4ffc6d62cdc` |
| `crates/metroflow-headless/src/akm4_footprint/midpoint.rs` | `eaa9dcf589bd128b45767080e1faf370a6ebf07e27c5ef4978ced65369b5b3fc` |
| `crates/metroflow-headless/src/bin/metroflow-akm3-k06.rs` | `aac8f31db220f04b7233fc0443e8df8a7617ae889d7a21b1647faaf8b15c2d16` |
| `crates/metroflow-headless/src/lib.rs` | `19ba60736bcadeef0c2ac24e4c51df0bcaf5d4cd8282cbbbac8165dce5bc2ad0` |
| `crates/metroflow-headless/src/akm4_footprint.rs` | `7cd5905ba7673e48634a414cac31aa80bc5e482fc6e647cbceeb1a2cff3b0f3f` |
| `frontend/src/metroflow_frontend/dispatch.py` | `dede93be2dd271645bdd531b4dac05198d60b529379f726a77d4d02d3237a3a1` |
| `artifacts/akm3_k06_timetable_20261129/C09_independent.py` | `a902aec0a1b43cef36d5bcd064525309e9aead35d7546abe3e38f9dca26d3526` |
| `A/R5.md` | `d9748313f583030095a829e5f14ebb0a00da8aa1a1414abe87dfd3ed45755a8d` |
| `A/R9.md` | `ddba477f9c2b980b543d7b84b508d080418f2a3cac14d8d196fc42b7875c5bc6` |
| `A/C4.md` | `e224e3348affb98ac3a8f5dd7c241e182c3f7e916df11c217378f4c276efb9a8` |
| `A/C06_header_red/RESULT.json` | `b70ec390d4d8c1cffd8103736797fbb568fa59969b55e2415ce8847b13db8e15` |
| `A/C06_header_green/RESULT.json` | `4454671d4508d197ea6961425a2c4a73a9b6749aa1e081067538688052e63865` |
| `A/C06_HEADLESS_REPAIR_INITIAL.log.gz` | `0aac9c585a4949ea0b793a0a727f591c0b3587c476ba2a1055c1777055872f8a` |
| `A/C06_verify.rs` final | `6fb685b326c38b346ae55c2e61d8e6d4c91689edba10028183ec7fa0320fe4ea` |
| `A/C06_VERIFY.json` final | `af5b362fb44bc13434d3ffd75160d1133616eedcc1e58f047d2f6933d4609cfa` |
| `A/C07_summarize.rs` final | `7cb3e2f660c5a893e7c3b278de4c3019412fcdb303810c64fcce2d0984f35ec7` |
| `A/C07_SUMMARY.json` | `9a7c83a60b9f92d871e6292c4c5e04d5d93086cfa0897e9ea7eb66780ab33995` |
| `A/C07_MATRIX.json.gz` | `5b1d56e10e0c657b1b15deee803f201ecade1bdeb1b9ed4bf3309d2395d9daed` |
| `A/C08_receipt_benchmark.rs` | `55a2ee0f65a2f81cbee301df2697b93476bb2e6c830049fcffdfd3c56992600b` |
| `A/C08_e1_benchmark.rs` | `21251949f8a025169008dde7d89f20839cc2b4536cb455be80191e9d55190813` |
| `A/C08_k06_runs/summary.json` | `43a0ad788d0550f59734dc61785a2374cd0d5fc509eb059eb07c7bc1750c1179` |
| `A/C08_E1_BENCHMARK.json` | `53868947749b638ec56766d8880905abe2cf80b66a5d4ad982ecbd130e3ffc90` |

Final measured binaries: K06 `0cd3804fc205a877f7bb27d6f3337bba87574860a977e8f778522a92260e695d`; E1 `3bee9d296204f0da62d405bfe464d66491acc97b8a8485fadf45307e7f8f22cb`.

The repaired behavior is implementation-verified by retained parent executions. Original E1 observer gates and global binary64 event/error questions remain unresolved within the stated scope. This review requests no further audit round or scientific campaign.
