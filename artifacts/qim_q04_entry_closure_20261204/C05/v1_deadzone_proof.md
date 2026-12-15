# Q04 v1 infrastructure witness: a proven quantization dead zone

## Finding and evidence status

The completed v1 H0A0 and H1A0 initial observations imply a permanent integer-demand dead zone for the declared fixed-population, fixed-choice, alpha=0.5 infrastructure witness. This is a negative result for the frozen v1 witness, not a failed unit test and not a new acceptance criterion.

**Derived:** under the implemented deterministic physical-input projection, every adaptive witness epoch has the same physical manifest and same physical MM fields as its own initial arm. Consequently the actual service-request and road-offer interactions are zero, and any positive late wait relief equals the initial relief instead of being strictly smaller.

**Implementation-verified:** a standalone native Rust checker imports the production response and transfer modules unchanged, reads both completed initial sources and verifies their byte identities, recomputes the actual full-denominator service costs, evaluates 10,000 native rate updates, and applies the actual transfer kernel for all first12 updates. The complete manifest remains exactly equal to the corresponding initial manifest in both arms. No physical day was launched.

The all-n conclusion is proved below. The finite 10,000-step calculation alone is not presented as an all-n proof. Likewise, this analysis does not claim a new physical execution, full Q04 completion, Q05 completion, whole-city convergence, or an empirical behavioral fit.

## Authority and source identity

The frozen v1 contract is:

- Repository: /home/cosmosapjw/metroflow_q04_entry_closure_20261204
- Contract: artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json
- Contract SHA256: 8cb1e040df5197012ea4aa9868300670326aa78f6e1213aa0481c16b5533421a
- Original C03 commit: b13623aad3949925cd3ba5555bf31f68a1dec4a3
- Original controller SHA256: 69979cdda759df78f717d1d997090f7ceb75137673c5988632bda2bbd9694ac4
- Physical engine SHA256 recorded in each n0 receipt: 83a83a69fc0efa5e79924f692a58af510054952804f0408ccb167f24ff273c0a
- HEAD observed during this analysis: fa403e0890fd4909a43f50628f8070d21a51fab5 (C04).

The imported response/transfer sources and the inspected physical MM/engine sources have no difference from the C03 commit. Git status showed only full_q04.rs modified among the five relevant source files while root was working on the new audit. Therefore actual source-file SHA256 values are recorded separately from HEAD; the dirty controller file is not silently attributed to C04 or C03.

| C03 source | Git blob | SHA256 of source inspected/imported |
|---|---|---|
| crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs | b55fe6a2e831172c6782e6d98bb67ac772eb5c00 | 3df14cba85af95816dfb48e3d89c4e5e4f00348772af42b103820f22c16a88cc |
| crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs | 8e27efba3bb3bfa3f35627f55ed183abf4d1a388 | 7b2015bb039e41bea4079c24c1ac58b1b53c3901467cc4cb93f97c6359c2c896 |
| crates/metroflow-rust/src/v1_qim_engine.rs | 17fa123916fc0ed176061fb59c7f975928ee140d | c65967b398811271eee23733338db5624e65cf184105f89615c5182a113720c1 |
| crates/metroflow-rust/src/v1_qim_mm.rs | 14bc3d5823a9533146cd87ea8710c1222c6dac6a | eb1790954bde5cd6c2b0285460f1d89e81d4cdd271f8f38a8b3242177cb5fab1 |
| crates/metroflow-rust/src/bin/qim_adaptive_growth/full_q04.rs | 51bae6a5b9b4fef94a35a9134dc709680c4cc503 | working file b7eeca1721ca097fb45155bb9e695033938912580f68a96ea626baa6d436b951 |

The relevant full_q04 witness path uses unchanged population and choice factors, computes the response from the prior completed service ledger, applies transfer_q04 to a clone of the previous manifest, writes full_q04_response into MM metadata, reseals identities, and runs a fresh representative day. The new read-only audit registration does not alter this path.

## Actual initial observations and calendar support

The checker reads /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v1/witness_h0a0/epoch_0 and the analogous witness_h1a0 directory. Their checkpoints and receipts bind manifest, MM, day and access bytes. All consumed files are rehashed at checker exit.

| Quantity | H0 bottleneck only | H1 same bottleneck plus crossing |
|---|---:|---:|
| Population P, persons | 103000 | 103000 |
| Initial rate r0 | 0.15 | 0.15 |
| Service cost C, seconds | 910.820613562157 | 910.7675859659661 |
| Common anchor Cstar, seconds | 910.820613562157 | 910.820613562157 |
| Cost relief Delta=Cstar-C, seconds | 0 | 0.05302759619087283 |
| Theta, seconds | 6553.722431713229 | 6553.722431713229 |
| Initial aggregate service quota | 15450 | 15450 |

The actual saved calendar—not a generic presumed daily schedule—has service outward support [36000,39600] seconds and return support [46800,50400] seconds. Work outward support is [25200,32400] and return support [61200,68400]; school outward is [28800,32400] and return [54000,57600]. The common bottleneck window is cell44, [21600,36000], throughput factor0.1. Thus the imposed bottleneck ends exactly at the beginning of service departures. This timing observation explains a plausible weak coupling mechanism; the quantitative dead-zone proof does not rely on this explanation.

## Real-arithmetic theorem

Let a representative physical day be deterministic as a function of its complete physical manifest, the MM fields actually decoded by the engine, the fixed grid, executable and routing law. This is the declared deterministic native model. Hold population P, work/school stocks, mode/time/destination factors, infrastructure within each H arm, grid and executable fixed.

Define

\[
\Phi(C)=\frac{r_0}{2}+
 \frac{r_0}{1+\exp[(C-C_\star)/\theta]},\qquad
r_{n+1}=(1-\alpha)r_n+\alpha\Phi(C_n),
\]

with r_0=0.15, theta=7200/log3 seconds, alpha=1/2. In this section r_0 denotes both the fixed baseline parameter and initial latent value, as the contract requires. Let M=P r_0=15450 be an integer. The actual transfer requests

\[
q(r)=\operatorname{round}(Pr),\qquad
D_{\rm quota}(r)=\min\{q(r),J-S\},
\]

where nonnegative Rust ties round upward, J=40000 and S=5150. The cap is inactive throughout the present interval because J-S=34850 exceeds15450.

Assume that the physical manifest produced by transfer is unchanged whenever q=M. That assumption is established for the present input by the code argument and exact native checks below.

**Claim.** If the initial physical cost is C_h and

\[
P|\Phi(C_h)-r_0|<\frac12,
\]

then for every n>=0 the same-arm physical manifest, decoded MM dynamics, realized requests, road vehicle offers and waiting objective remain equal to their own n0 values. In particular q(r_n)=M at all n.

**Proof.** Initially the physical input and rate are the stated ones. Suppose the physical input remains the initial input through epoch n. Determinism gives C_n=C_h. Because alpha lies in [0,1], the update is a convex combination of r_n and the fixed target Phi(C_h). Induction therefore gives

\[
r_n\in[\min(r_0,\Phi(C_h)),\max(r_0,\Phi(C_h))].
\]

The strict bound places Pr_n inside (M-1/2,M+1/2), so q(r_n)=M. The transfer premise then preserves the physical manifest, and the MM response change affects binding/observer metadata only. The next physical day has the same dynamics and cost, closing the joint induction. Every observable that is a deterministic functional of that day is unchanged. This includes actual person requests and vehicle offers even though their integerization need not equal each fluid purpose target separately. QED.

A convenient sufficient condition follows from differentiation:

\[
|\Phi'(C)|=\frac{r_0}{\theta}
 \frac{\exp[(C-C_\star)/\theta]}
 {(1+\exp[(C-C_\star)/\theta])^2}
 \le \frac{r_0}{4\theta}.
\]

Both sides have units of inverse seconds; P times a rate change has units of persons. Since Phi(Cstar)=r0,

\[
P|\Phi(C_h)-r_0|\le
\frac{Pr_0|C_h-C_\star|}{4\theta}.
\]

For the actual H1 cost this upper bound is0.03125232910324887 persons, with a distance about0.46874767 persons to the positive rounding boundary. H0 is exactly at the anchor. No global traffic Lipschitz assumption is used: the only derivative is that of the explicitly calibrated scalar response, and physical constancy is proved by unchanged input.

## Exact native binary64 invariant

The mathematical real-arithmetic bound is not used to hand-wave away floating-point effects. Let T be the actual binary64 value returned by service_propensity for the actual fixed cost and fixed Params. Repeating the same function on the same bitwise inputs gives the same T under the pinned native implementation.

For alpha=0.5, the two multiplications by one half are exact for these normal finite numbers. The correctly rounded addition of their positive half-values lies between the two representable endpoints. Hence the native map

\[
x\mapsto {\rm fl}\bigl(0.5x+0.5T\bigr)
\]

preserves the closed binary64 interval with endpoints r0 and T. Positive binary64 multiplication by the exactly representable P is monotone. The checker directly evaluates both endpoint products and verifies their strict containment in the same half-integer cell.

Native H1 results are:

- T=0.1500003034206709.
- P*T=15450.031252329101.
- P*r0=15450 exactly.
- Both endpoint products are strictly inside [15449.5,15450.5).
- Every one of10,000 updates remains in this interval and rounds15450.
- The native rate reaches a fixed floating value at update35.
- At n12, r=0.1500003033465936 and P*r=15450.03124469914.
- H0 has T=r0 and is already fixed at update1.

The endpoint monotonicity/convexity proof establishes all n; the10,000 updates independently check the implemented path and termination into a floating fixed value. No undocumented libm error bound is needed to convert an exact-real Phi into T: the proof uses the actual native target as an endpoint, and the enormous observed distance to the rounding boundary is recorded explicitly.

## Why the actual transfer and MM consumer preserve the physical day

In transfer.rs, transfer_impl performs the following relevant operations:

1. requested=(P*next_rate).round().
2. Service demand is the minimum of this request and the integer shared service cap.
3. The calendar service target is set to that demand.
4. calendar.config[1]=(school+requested)/P.
5. Home stationary flags depend on the comparisons of integer mandatory/requested/realized totals with the same P.
6. Choice rows, mode factors and departure profiles are transported from the previous input. In the witness branch these factors are fixed; the outward/return support and road geometry are not changed.
7. Latent continuous rate, service_requested_continuous, and the quantization residual are returned in the diagnostic transfer report. They do not enter an unrounded physical calendar field.

At q=15450, all listed physical quantities equal the input's values. The implementation check passes the saved complete manifest through the actual transfer_q04, compares every JSON field to the initial manifest, and finds exact equality at every n1..12 for both arms. The comparison is stronger than an aggregate quota check.

The physical MM decoder is the private MmIn in v1_qim_mm.rs. Its decoded fields are manifest_static_identity, rules, nodes, xy, walk, bike, doors, service, and optional closures. It does not decode full_q04_response. MmNet::build separately copies identity for the report; its only use outside construction in this module is the reported input_identity. The engine's mm_id contributes to canonical run/model identity, and live_binding is checked/serialized in restart headers. Source inspection of all these uses finds no dependence of physical stepping, route selection, demand integerization or sampling on the hash or full_q04_response value.

Thus response metadata does change MM byte identity and may change run-spec/model/checkpoint binding bytes. It does not change the physical solution. The checker confirms that adding response metadata changes identity while preserving every decoded MM field. **This is not byte identity of the complete slow checkpoint, nor permission to relabel adaptive metadata changes as a full-identity replay.** The frozen contract's full-identity reuse rule is retained. Here the narrower physical projection is used only to prove a negative result.

## Consequences for the frozen witness gates

Write H in {0,1} for infrastructure, A in {0,1} for frozen/adaptive rate, D for actual service requests, V for actual offered road vehicles and Y for the declared waiting occupation objective. The theorem gives, for every n,

\[
D_{h1}(n)=D_{h0}(0),\quad
V_{h1}(n)=V_{h0}(0),\quad
Y_{h1}(n)=Y_{h0}(0).
\]

The frozen arms are unchanged by their authorized exact reuse. Therefore

\[
\overline{(D_{11}-D_{10})-(D_{01}-D_{00})}=0,
\]
\[
\overline{(V_{11}-V_{10})-(V_{01}-V_{00})}=0.
\]

Both required strict positive induced-actual interactions fail. Also

\[
\overline{Y_{01}-Y_{11}}=Y_{00}(0)-Y_{10}(0).
\]

If initial relief is positive, it persists without partial rebound and violates the strict upper bound in the v1 partial_rebound criterion. If it were nonpositive, the initial-relief criterion would already fail. A latent rate rise of approximately3.03e-7 cannot rescue the contract, which explicitly forbids latent-only success.

These conclusions concern the fixed witness. They do not invalidate the calibrated long-growth experiment, Rule-B capacity checks, the historical nodewait prerequisite, or the distinction between continuous work capacity and per-purpose integerization.

## Useful quantitative exposure scale

For a constant positive cost relief Delta and alpha=0.5,

\[
P(r_n-r_0)=
(1-2^{-n})\frac{Pr_0}{2}
\tanh\!\left(\frac{\Delta}{2\theta}\right).
\]

The exact-real half-person boundary is

\[
\Delta_n =
2\theta\operatorname{atanh}
\!\left(\frac{1}{Pr_0(1-2^{-n})}\right).
\]

The stationary limit is obtained by dropping the (1-2^-n) factor. Native evaluation gives:

| Endpoint | Cost relief at first half-person boundary, seconds |
|---|---:|
| Stationary limit | 0.8483783094969441 |
| n10 | 0.8492076138096392 |
| n12 | 0.8485854836892507 |

These are diagnostic scales for the scalar law under a constant observed cost. They are not proposed acceptance thresholds, not guarantees that an altered city will have those costs, and not guarantees that a one-person fluid quota change will satisfy both realized interaction and partial rebound gates.

## Principled next experiment and authority boundary

The existing v1 contract and its outcome must remain frozen. Changing the bottleneck duration, retuning theta or selecting another late window after seeing this failure cannot turn v1 into a passing experiment. Preserve these initial observations, native source/code/binary hashes, the complete proof and checker logs as a v1 negative result.

The broader original Q04 goal allows an evidence-driven new physical design within its declared synthetic explanatory scope, subject to the R01 maximum of five productive correction/research rounds. A separate v2 experiment can test a common bottleneck that actually overlaps service travel.

The minimal required design change is common to H0 and H1: retain cell44, throughput0.1, fixed population and initial choices, and extend the bottleneck through the actual service outward and return support. An explicit candidate is [21600,54000) seconds, which includes both observed service supports plus a predeclared3600s post-return buffer. Its purpose is to create exposure in the modeled service channel; it is not a promise of a desired result. Root must freeze the chosen window and the new source/input identities before any v2 physical outcome.

Retain the same calibration targets, theta=7200/log3, alpha=0.5, twelve lagged updates, n10..12 late window, actual-request/vehicle inequalities, waiting objective, grids and replay/restart requirements. Measure v2's common anchor from its newly executed H0A0 n0 using the same fixed-anchor rule; do not hand-select an anchor or copy v1's anchor while silently changing the baseline. Freeze a new contract/design version and record all departures from v1. Any reuse of unaffected long-run or calibration evidence requires an explicit old-identity consumption mapping, not relabeling the raw results as v2 executions.

A failure of the new design must remain a failure. Extending the window may still leave costs below an integer threshold or may alter the sign of the nonlinear waiting interaction. The actual predeclared effect gates must decide.

## Reproduction and artifact hashes

Directory: /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/witness_deadzone_analysis

- check.rs imports actual production full_response.rs and transfer.rs by absolute path.
- run.sh links existing serde/serde_json/sha2 rlibs from the already built control target. It invokes rustc only for this tiny standalone checker; no backend or physical campaign build is performed.
- build.exit=0 and run.exit=0.
- result.json includes all consumed input and source SHA256 values, endpoint checks, all first12 transfer reports, observed profiles/windows and explicit full_q04_completion=false.
- Consumed files are verified unchanged at the end of the checker.
- check.sha256 records the following identities.

| Artifact | SHA256 |
|---|---|
| check.rs | af9b926e0e76e9c5ddd0fdd3d878c99234eb6e72bd3852732f7e263860876acf |
| check executable | 3b4f7cbf9b5f1ea1233ee717f2c767af953e8b91071930c621ab8ee7bf0de558 |
| result.json | ded26aa110804332f1d7996be1a2076a52e0a24954c9bded1c9073ac65243207 |

No production source, frozen bundle, old RAW file or Git state was changed by this analysis.
