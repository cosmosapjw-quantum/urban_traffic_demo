# QIM LUTI native observer research, 2026-12-02

## R1. Scope and contract

Base fefea5efa0827e7c5e24cf782f502851aad62adf, clean local/remote. Original PRD/spec 0492364 and constitution 6524500 require 100k mesoscopic city, delayed accessibility feedback and deterministic replay. The LUTI lane has 43 prior five-epoch campaigns and the remaining uncertainty is block feedback and observer cost. Scope this cycle to a computationally independent native full-denominator audit and exact in-place observer optimization. V03 acceptance and E1/E8 exact frontier remain historical fixed contracts. Scientific execution and measurement are Rust; Python archive is independent oracle. No E9 promotion. Units: seconds and persons, impedance dimensionless.

## R2. Evidence and physical map

Read v1_qim_mm.rs::mm_full_access: each requested outward person contributes a fate, completed cost T in seconds, and q=exp(-T/tau); others contribute q=0. The existing Python access_identity_check.py checks row and city ledger and calendar, and does not handle sparse zero-request rows. Current native observer expands integer occupants into a sorted cost vector per origin and clones it before sorting. Source reference: Hansen (1959), How Accessibility Shapes Land Use, doi:10.1080/01944365908978307, opportunity impedance context; Chan, Golub and LeVeque (1983), doi:10.1080/00031305.1983.10483115, roundoff in variance algorithms. Existing Rust growth/transport models are reused, and observed full records are finite census data.

## R3. Exact conservation contract

Let R,C,U,F,M,S be nonnegative integer requested, completed, unreachable, unfinished, unsupported and stranded persons. R=C+U+F+M, S<=F, 0<=B0<=B1<=C. For a disjoint union, addition preserves each equality and inequality, since all terms are additive and all slacks are nonnegative. Thus a streaming audit uses six counts and fixed budget counts per row plus city totals, with zero-request rows contributing exactly zero. City completion probability is sum C/sum R (denominator positive), and is the R-weighted mean of block probabilities. The calendar witness is R approximately min(.5P,J)+min(.2P,J) under the historic rounding bound 1 person. Any fractional count outside representation must be rejected by the native audit.

## R4. Cost lower bound and representation

For n independently supplied rows, an exact audit of local conservation needs Omega(n) inspected rows: if row j is unread, alter C_j by one while keeping the rest of the document fixed. The algorithm receives identical inspected values despite a changed truth value. A linear scan attains the bound using constant additive state plus a row identity set for duplicate detection. Parallelization is across independent files; work Theta(total bytes+rows), span at least max(single-file work,total work/p). Indexed parallel collection preserves file order; it does not change floating-point sums within a file. In the observer, sorting the owned vector in place removes an O(N) clone without changing ordered f64 values. Repeated-cost compression is only an exploratory alternative because 16B pairs can exceed 8B expanded entries.

## R5. Proof of observer equivalence

For origin o the completed multiset contains T_1,...,T_K (one per person), sorted by total_cmp. The observer computes B_j=#(T<=b_j), E1=sum exp(-T/tau), E2=sum exp(-2T/tau), and D=sum T in that order, then mean impedance E1/R, conditional mean D/K, and full median T_(ceil(R/2)) if that rank is <=K. Sorting the originally owned vector or a byte-identical clone induces the identical sorted sequence, including signed zeros. A fused forward loop with independent accumulators initialized at zero executes each original add sequence in the same order; no reassociation or changed exp argument is needed. For Rust f64 iterator sum verify the initial accumulator and exact binary64 output with the baseline; if a signed-zero difference occurs keep the explicit original sum. Budget counts remain integer. Per origin peak clone omission saves 8K bytes of logical payload at that origin. It leaves median sorting O(K log K).

## R6. Independent derivation and conditioning

Independent reviewer derived centered OLS merge: n=n_a+n_b, dx=mu_xb-mu_xa, dy=mu_yb-mu_ya, w=n_a n_b/n; Sxx=Sxx_a+Sxx_b+w dx^2, Sxy=Sxy_a+Sxy_b+w dx dy. Expansion of centered sums proves the formulas. beta=Sxy/Sxx only if Sxx>0; residual y-mu_y-beta(x-mu_x). This remains descriptive under spillover and nonrandom growth. For independent vehicle clusters with common score variance sigma^2 and occupancies m_g, Var(mean)=sigma^2 sum m_g^2/R^2 and design effect sum m_g^2/sum m_g; identical occupancy m gives sqrt(m) SE multiplier. Liang and Zeger (1986), doi:10.1093/biomet/73.1.13, supplies cluster estimating-equation context. Network-wide dependence makes independence a separate assumption; archived access rows cannot identify cluster membership. Independent review confirmed zero-request schema exception and exact sorted-loop approach.

## R7. Numerical discrimination

Run the historical Python audit once as an independent archived oracle across the available raw records (see historical_audit.txt). Compute a small finite exact counterexample to the assumption that missing completed persons have no effect: R=3,C=1,T=tau ln2 gives full impedance 1/6, survivor mean 1/2, median undefined. For occupancies 2 and 1 at independent common variance, design effect 5/3. Rust regression will test these semantics and malformed rows; same-input observer bytes compare against the previous release binary.

## R8. Decision

Select the exact in-place sorted observer and a typed native batch audit implementing the six fate coordinates, budget slack, city and calendar checks. Add strict row identity/finite-value checks; sparse zero-request records are supported. Use integer counts on this known exact range, checked addition. Native audit reports ordered per-file counts; a batch can retain O(files) summaries, not all parsed documents. Do not claim block causal effect from current archived observations or claim universal parallel speedup.

## R9. Implementation contract

Input: directory with CAMPAIGN/access_N.json, full schema qim_access_full_v1, positive tau, finite end; row IDs unique within record; full totals and resident counts are exact integer people <=2^53; budgets exactly two, ordered nonnegative. Output deterministic JSON with records, rows, totals, violation descriptions (including malformed files); nonzero exit when violations exist. Audit is a research observer, never fallback traffic execution. C5 will integrate native CLI, uses rayon indexed par_iter and optional worker count, default one; C8 compares scalar and parallel whole-process data with original oracle and reports time/memory. Observer change must match full accessibility files and final state digests on an actual Valley day.

## R10. Handoff

Complete theory with constructive conditional proofs above. Exact state/demand and current QIM defaults preserved. C1 baseline native build, C2 typed data and ledger, C3 optimization, C4 bounded parallel scan, C5 CLI, C6 unit and integration tests, C7 actual Valley parity, C8 archived batch/performance, C9 independent diff review, C10 verified publication and compact backup. Cluster inference and causal controls remain open because the aggregate input lacks their identifying variables.

## C1. Baseline and additional independent checks

Baseline binary and inputs pinned in baseline.sha256. Actual Valley C3 epoch 3 day, 86,400 s, dt=5 s, 8 GiB AS and one worker. The independent reviewer scanned 260 files and 56,680 positive rows. For p=C/R and q in [0,1] with q=0 when incomplete, Cauchy gives (sum q)^2<=C sum q^2; q^2<=q gives mu^2(1/p-1)<=Var(q)<=mu(1-mu). Zero completed implies zero mean and variance. All 56,680 rows satisfy the bounds and median rank checks at 1e-12. Minimum lower-bound slack .00447107217405, minimum upper-bound slack .132230149628. Same person scores (0,0,1,1) clustered as singletons or pairs have unequal independent-cluster sandwich variances, so current aggregate records cannot recover occupancy clustering.

## C6–C7. Native implementation and real-day parity

Release tests: 43 passed, 2 ignored, 378 filtered. A fixture with one completed out of three requested, a sparse no-request block and malformed variants exercises the proof conditions. On the matched Valley epoch-3 day both full accessibility JSON files and all recorded physical state digests matched byte-for-byte; persons, vehicles and multimodal receipt fields also agree. One measured old/new day yielded 13.0855/12.9567 s and 641691648/641630208 B RSS. This single pair under shared host load does not resolve end-to-end performance. The clone omission is an analytic reduction of per-origin temporary payload and the fused observer preserves the sorted accumulator sequence.

## C8. Batch audit and resource economy

Three fresh processes per mode, current archived 260 files and 56,680 rows, address-space bound 8 GiB, shared workstation, warm-cache sequential rounds. The old Python independent oracle returned zero violations in each run. Rust one/four-worker outputs are byte-identical over all six runs and contain zero invalid files. Rust additionally tests the moment and rank conditions. C8_benchmark.json stores actual launch-inclusive wall/RSS and C8_audit.json stores all per-file counts. No explicit SIMD speedup claim: the fused two-element budget loop can be lowered by the compiler but no SIMD counter was collected.

## C9. Independent source review and correction

Reviewed the actual diff including producer's sorted binary64 reduction, sparse rows, integer safety,
deterministic indexed collection and CLI output. Identified a count parser alias: an integer literal
2^53+1 rounded to 2^53 through f64, and zero completed could pass a small nonzero score via tolerance.
The parser now keeps JSON integer literals exact via Number, rejects integers above 2^53, and requires
both mean and SE exactly zero for C=0. Decimal/exponent spellings are interpreted in the producer's
binary64 domain. Arbitrary precision lexical auditing is outside that input contract. No global
serde feature change. The new boundary and sparse/moment tests both passed. Batch violations count
invalid files (first diagnostic per file); rows counts successful rows. This checks block aggregates,
city totals and calendar consistency; OD/hour record checks and provenance validation belong to separate
consumers. Parsed row storage is O(max rows per file × workers) plus O(files) summaries and per-file
identity sets; only additive arithmetic uses constant summary state. The independent reviewer
also confirmed signed-zero initial accumulators and ordered sums.

## C10. Disposition

Final C9 binaries produce byte-identical access audit JSON in six runs (one and four workers,
three each) and the real Valley day reproduces the original state digests and complete access bytes.
Final native audit median 1.57 s / 2408 KiB at one worker, 0.41 s / 2408 KiB at four workers.
Historical independent Python oracle median 9.33 s / 38556 KiB (three fresh launches).
Observed audit acceleration 5.94x single-worker and 22.76x four-worker against that oracle;
3.83x four-versus-one. The Rust audit checks additional statistical invariants and skips unrelated
JSON structures rather than materializing them. The observer's day runtime remains dominated
by transport simulation. Single matched day timing and RSS vary with host load.
No independently measured SIMD gain; retain arithmetic order and prioritize the demonstrated
parallel path and reduced allocations. Rust backend/Python frontend architecture retained.
Other historical Python analysis scripts, cluster uncertainty, growth calibration and exact E8
frontier remain open. Original V03 acceptance, E9, and main/release are outside this scope.
The finite proofs are conditional results and implementation contracts, with no claim of novelty
over standard conservation, moments or cluster methods.

Reproduce using artifacts/qim_luti_native_observer_20261202/REPRODUCE.sh with the raw archive,
prior baseline binary, and a fresh output directory. All prior unique raw data are retained.
The local consolidated bundle includes the initial LUTI report branch, continuation branch, and
this observer branch based on 10ed737d. Historical exact refs and previous backup identities are
preserved in the consolidated backup receipt.
