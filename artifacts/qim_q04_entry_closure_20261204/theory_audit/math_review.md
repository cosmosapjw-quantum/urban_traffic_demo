# Independent adversarial mathematical audit — full Q04

Date: 2026-12-04 UTC. Reviewer task: /root/q04_math_audit. Device: cosmosapjw, edd1b263-56a0-4391-8a2a-677dd00eabf5.

Final disposition: the corrected conditional theory was accepted at the exact final identities in Section 9. Sections 1–8 preserve the original review and its counterexamples; Section 9 records verified corrections and closes this audit.

## 1. Verdict and scope

The finite causal-majorant theorem, real-arithmetic rate bound, scalar rounded-quota bound, known-anchor calibration inverse, exact projectability criterion, positive-measure F9 duality, and waiting-occupation counterexample are mathematically sound under their stated or explicitly tightened premises. Independent exact-rational checks reproduced the nontrivial numerical examples. These findings support a conditional full-Q04 theory foundation; they do not establish a whole-city contraction, empirical prediction, a certified binary64 error bound, or integrated full-Q04 completion.

Corrections are needed in the final authoritative theory/contract: separate continuous growth targets from rounded growth observations; include actual observation/history/index work and storage in the routing envelope; tighten the normal-half arithmetic premise, block-allocation witness, F5 uniformity, and generalized-alpha wording. The first contract snapshot also had ambiguous service response targets, a mixed-unit tolerance and an effective-observation omission. A later contract read independently confirms those three have been corrected.

This was source inspection plus independent mathematical derivation and tiny nonmutating Python calculations. No production source was changed, no city simulation, production build, Rust test suite or Git command was run. The only output written by this audit is this file. Author verdict strings in provenance.json were treated as claims, not evidence of correctness.

## 2. Exact evidence identity

The reviewed donor document is:
 /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/donors_vigil_rkte/THEORY_DONOR_DERIVATIONS.md

Its SHA256 at initial review was e541ba2265c43b5f19ad23048dccd035f4f0a9a5582cfaa9a83e6348b50252dc. The companion provenance.json SHA256 was ebb5128fe73b87728c7543b96164937634fecec93e781895aeac9631bc0ceae2.

Actual current target source was read from /home/cosmosapjw/metroflow_q04_entry_closure_20261204. Independent byte hashes match the donor's recorded raw hashes for these three files:

| Relative source | Independently measured SHA256 |
| --- | --- |
| crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs | cdcfda5aaa0167a2eea7c00c59e3da52b2f75a62c6bb0288b735267e25bbe0fc |
| crates/metroflow-rust/src/bin/qim_adaptive_growth/trajectory.rs | 8f451f53b291cee73efb16843ac88eecb5868ba793d82cc2dcb0faab545c38fd |
| crates/metroflow-rust/src/qim_luti.rs | 278bd776d3a8f25d44c5f1fdac71507cd11fa9570ba27640df92c2809425326d |

The donor reports MetroFlow commit 1494306f41ff97a7d9a724789f0cb6aeb5807722. This audit independently establishes matching working bytes for the selected files, not a new Git HEAD/blob verification.

Additional source identities independently read and hashed:

| Source | SHA256 |
| --- | --- |
| VigilODE causal_majorant.rs | 765e27db9f0ab5839ce0d213ad82f940a9e06394e2211fd678b51dc401649b91 |
| RKTE source/03_closure.md | 603f8ee2b1198d3b7c032f16a7a0fa6b59d4ad0d591c24e75e558a56d561917d |
| RKTE source/03b_source_hierarchy.md | 8a04b5fecd0f471e86268553b13de4931e757f54121e6eb8a9f21416a54b235f |
| MetroFlow crates/metroflow-rust/src/v1_qim_route.rs | 9e6a62e11364b1412baf4a81f8ec4f941d6682bc2bc4f693c5bbfd49cf277d8a |

The first revised full_q04_contract.json reviewed had SHA256 84bd520d71b611e2e5a5a7159bce0865b6e7b955fc6f368235d452d05b878654. The later contract read during this audit had SHA256 a98bd83098a13e1f5d4adbe5666575274d7893af376e5e67fdb3b4ac5a16891a.

Additional requested review snapshots:
- docs/qim/q04_entry_closure/R03.md: 4db94be2e2d9002d074fd0860bd9e43607c670d0a518e765eb530fed0df73a82.
- docs/qim/q04_entry_closure/R04.md: d20dbb22182f7f70fccac9f18608c07f50c9eb7fc65b6870dc126356138a4350.

Later parent edits are outside these snapshot identities and require their own provenance. The preserved donor RAW should not be silently rewritten to erase the findings.

## 3. Contract findings and correction status

### C1. Stationary service response versus one-step response — corrected in later read

Premise: the sigmoid inner propensity is Phi(C), and r_next=(1-alpha)r+alpha Phi(C). The calibration proposal sets Phi(Cstar-d)=1.25 r0 and Phi(Cstar+d)=0.75 r0 with alpha=1/2.

Result: starting at r0, the next rates are 1.125 r0 and 0.875 r0. An implementation comparing r_next directly to 1.25 r0/0.75 r0 would reject the intended model or silently calibrate a different one.

Evidence: the donor §6.1 already makes the distinction. The first JSON used generic low_cost_response_over_r0/high_cost_response_over_r0 names. The later JSON explicitly says “stationary inner service propensity Phi/r0, not one-step next rate” and records the two one-step values.

### C2. Mixed-unit absolute tolerance — corrected in later read

Premise: the initial JSON put one absolute_numeric_tolerance=1e-12 next to both rate residuals and parameter recovery.

Counterexample: with laboratory anchor 43200 s, r0=0.15, alpha=0.5 and theta=7200/log(3), the donor's nondegenerate two-step design in ordinary Python binary64 recovers:
- nominal theta = 6553.722431713229 s;
- recovered theta = 6553.722431713222 s;
- absolute difference = 6.366462912410498e-12 s.

Thus a blanket absolute 1e-12 s recovery gate rejects this valid fixture. This calculation is an illustrative floating check, not a universal libm certificate.

Correction observed: the later JSON uses rate_absolute=1e-12, time_absolute_s=1e-8, time_relative=1e-12, growth_continuous_absolute_persons=1e-8 and exact integer counts. The consumer must specify how relative and absolute criteria combine and must apply them to the stated quantities. These tolerances establish acceptance criteria, not a proven arithmetic enclosure.

### C3. Effective observations versus calendar epochs — corrected in later read

Premise: beta_n=1-alpha_n for an actual observation; a missing/held update has alpha_n=0 and beta_n=1.

Result:
 (3/4)^26 = 2541865828329/4503599627370496
            = 0.0005644075936237503 < 0.001.
Twenty-five is the minimum count for the same strict threshold:
 (3/4)^25 = 0.0007525434581650003;
 (3/4)^24 = 0.0010033912775533338.

Two missing observations in 26 calendar epochs therefore violate the alpha_min=1/4 memory threshold. Requiring 26 effective observations is conservative and unambiguous.

Correction observed: the later JSON explicitly requires 26 effective service-response observations or FAIL for that premise, and records observation mask, N_eff and product(1-alpha). This is adequate. It remains a direct initial-mode bound at a prescribed forcing sequence.

Source bridge: transfer.rs 387–392 freezes on None; trajectory.rs around 142 instead calls service_cost(...).ok_or("missing service observation") and aborts if missing. A successful current trajectory therefore has observations at every adaptive step. The generalized future missing-freeze consumer must still implement and record its own masks correctly.

### C4. Rounded growth targets do not uniquely identify theta_growth — must fix target semantics

Premise: new R03 defines actual requested inflow
 g(W)=round(G(W)),
 G(W)=1000 [1/2 + 1/(1+exp((W-Wstar)/theta_g))].

The continuous targets G(Wstar-d)=1250 and G(Wstar+d)=750 with d=7200 s determine theta_g=d/log(3) uniquely.

Counterexample to identification from integer targets alone: if only g(Wstar-d)=1250 and g(Wstar+d)=750 are observed, nearest rounding permits a nonzero parameter interval. For positive half-away rounding and the symmetric pair, both outputs occur throughout the open interval approximately
 6537.842500471957 s < theta_g < 6569.658379218269 s,
whose width is about 31.815878746312592 s.

Derivation: at +d the unrounded propensity fraction may be any p in (0.2495,0.2505). The paired -d target removes the endpoint tie cases but not the interior. Then theta_g=d/log((1-p)/p). The nominal value lies strictly inside that interval.

Required correction: label 1250/750 as exact unrounded G targets for calibration. Validate the rounded native outputs separately. Do not claim that two integer growth counts uniquely recover a real theta_g. The same warning applies to latent service rates inferred from capped or rounded totals.

## 4. Positive mathematical checks and literal premise repairs

### 4.1 Finite causal majorant

Premises: finite component count s; a>=0; H entrywise nonnegative and strictly lower triangular; actual local inequalities d<=a+Hd.

Result: H^s=0, so E=sum_(k=0)^(s-1) H^k a is the unique solution of E=a+HE. Forward induction gives d<=E. No spectral or global contraction assumption is needed. The example a=(1/10,1/20,1/50), H10=2, H20=1/4, H21=3 gives E=(1/10,1/4,159/200), independently checked exactly.

The source validates exact structural zeros and nonnegative finite coefficients. Its forward solve and path-sum algorithms have the correct causal algebra. A floating enclosure additionally requires outward elementary arithmetic, enclosing inputs and finite valid intermediates. Those are independent premises; neither a sampled residual nor a “Bounded” label establishes them.

Flattening epoch-indexed vectors into a chronological block ordering is valid for d_(n+1)<=A_n d_n+b_n with A_n>=0. The city supplies no automatic A_n merely because the rate subsystem has one.

### 4.2 Rate slope, ordered memory and error propagation

For fixed positive r_b and theta, Phi lies in (r_b/2,3r_b/2) and
 |Phi'(C)| <= L = r_b/(4 theta).
Equality is attained at the anchor. Convex updates with alpha in [0,1] preserve the interval. Both actual baseline values, weekday 0.15 and weekend 0.4, give valid fractions below one. A general statement that rates are participation fractions also needs 3r_b/2<=1; the mathematical interval lemma itself does not.

The ordered variation-of-constants formula is correct. Its weights are nonnegative and sum to one. Reversing inputs changes the final rate: from r_init=3/20, the inputs (1/8,3/16) give 13/80 and the reversed inputs give 47/320; their difference is 1/64 despite the same input sum.

With identical parameters and observation masks,
 e_(n+1) <= beta_n e_n + alpha_n L epsilon_n + rho_n.
The finite product/sum formula and, for alpha=1/2, the expression
 e_N <= 2^-N e0 + L epsilon(1-2^-N)+2 rho(1-2^-N)
are correct. Anchor error adds to cost error in the cost-minus-anchor argument. Temperature, r_b, alpha or mask changes require new terms.

Independent exact checks reproduced e1=1/6400, e2=3/12800, e3=7/25600, e4=3/10240 for r_b=3/20, theta=7200, epsilon=60 s and zero initial/arithmetic error.

A direct counterexample prevents interpreting beta^N as closed-loop contraction. Near r_b let
 C(r)=Cstar-(2/L)(r-r_b).
Then the closed-loop update derivative at r_b is
 1/2 + (1/2)L(2/L)=3/2.
On a sufficiently small rate interval around r_b, C remains inside [0,86400] with laboratory anchor 43200 s. Direct initial-memory attenuation and endogenous feedback amplification can therefore coexist.

### 4.3 Roundoff contract — tighten the half-operation premise

The proposed bound
 rho <= (1/2)delta_Phi
        + u[(1/2)|r_hat|+(1/2)|Phi_tilde|], u=2^-53,
is valid when the two half multiplications are exact and the final addition satisfies the usual normal-result relative-error model.

Literal defect: “normal input rates” alone do not guarantee exact multiplication by one half. Let r be the smallest normal binary64 number plus its next representable increment. Then r is normal, but r/2 is halfway between subnormals and rounds by half a minimum-subnormal unit. This was independently checked.

Repair: require the half-scaled quantities to remain normal, or to be exactly representable subnormals; otherwise include absolute underflow allowances for the affected operations. Actual Q04 rates around 0.1 satisfy the safe premise by a vast margin. This is a defect in the general wording, not a demonstrated Q04 numerical failure.

The displayed equation uses a nu-looking symbol where the text defines u; use one consistent symbol.

Delta_Phi still requires a separately justified error bound for parameter representation, cost/anchor subtraction, division, exp, denominator and final arithmetic. The existing trajectory tolerance of 1e-14 is an empirical acceptance allowance, not such a proof. A coarse/fine cost discrepancy is not automatically error relative to an exact traffic solution.

Source detail: num in qim_adaptive_growth/mod.rs 37–41 enforces nonnegative finite values. However, transfer::service_cost permits cost<=86400*done+1e-7. Exact C<=86400 needs a physical ledger premise or an explicit admission-slack term; it is not a literal consequence of that tolerant test alone. This tiny slack does not threaten exp overflow in the stated normal cost domain.

### 4.4 Scalar quota bound and quantization

For K=J-f min(sP,J), f in [0,1], s>=0,
 K=max(J-fsP,(1-f)J).
This gives |Delta K|<=|Delta J|+fs|Delta P|. Nearest rounding is monotone and min is nonexpansive in the maximum norm, so the donor's scalar total-quota bound is correct when both compared states satisfy the premises:
 |Delta Q| <= max{r_max|Delta P|+min(P,P_hat)|Delta r|,
                  |Delta J|+fs|Delta P|}+1.

At identical P,J it becomes P e+1. The reported P=106000 bounds are exactly 281/16, 827/32, 1919/64 and 4103/128.

The additive one cannot be discarded uniformly. With P=J=1,000,000, s=1/5, f=1/4 and
 r_±=(150000.5 ± 10^-12)/P,
the cap is inactive and the total quota changes from 150000 to 150001. Yet P|Delta r|=2*10^-12. The additive error tends to one as the perturbation shrinks. This is a concrete scalar discontinuity, not an OD-route or traffic-cost Lipschitz theorem.

The integer-to-binary64 conversion caveat at 2^53 is correct. Floating product/cap error must be bounded and added separately. Calling admission tolerances an error proof would be invalid.

### 4.5 Synthetic service calibration and identifiability

For the generalized family with alpha in (0,1), the continuous targets yield
 Cstar=C_b,
 theta=r_b/(4 kappa),
 alpha=1-2^(-Delta_s/h).
The half-life is a held-input relaxation half-life.

Literal repair: donor Lemma 6 says “in family (1),” but (1) hardcodes alpha=1/2. Arbitrary h belongs to the explicitly generalized alpha family. For example h=2 Delta_s requires alpha=1-1/sqrt(2), which is not the fixed-alpha source law. The nominal h=Delta_s case is consistent.

Known-alpha inversion from uncapped latent before/after rates is correct for interior p, distinct logits and positive inferred theta. Recovering alpha from an anchor experiment is valid only when r_init differs from r_b and the anchor/asymptotes are actually known or independently fixed. The conditioning derivatives in the donor are correct: small r_b-r_init, small alpha, saturation p near 0 or 1, and nearly equal logits amplify errors.

If the anchor is genuinely unknown, “an anchor experiment” cannot be assumed without explaining how it is located. A noncircular alternative is two successive transitions at the same known cost with r1!=r0, which identify beta=(r2-r1)/(r1-r0), followed by an independent distinct-cost transition to obtain the two logits. This extension is optional for the declared-anchor campaign.

The laboratory anchor correction is mathematically valid because the sigmoid depends on C-Cstar. Laboratory 43200±7200 s and held-outs 43200±14400, 43200±3600 and 43200 s all lie in [0,86400]. Applying the response scale to a separately measured city anchor does not authorize negative physical cost fixtures.

For theta=7200/log(3), the ±14400 held-outs have propensity ratios 1.4 and 0.6 and first-step ratios 1.2 and 0.8. With weekday r0=0.15, Phi is 0.21/0.09 and r_next is 0.18/0.12. These values were checked exactly from logistic fractions 9/10 and 1/10. The ±3600 values agree with the donor sqrt(3) formulas.

### 4.6 Growth response, integer realization and conservation

Define continuous G and integer g as in C4. For theta_g>0,
 500<G(W)<1500,
 |G'(W)|<=L_g=1000/(4 theta_g).
The derivative has units persons per epoch per second of cost, or simply persons/s when the epoch request is the quantity being compared. The actual integer request has no global derivative at its thresholds, but
 |g(W)-g(W_hat)|<=L_g|W-W_hat|+1
holds for identical parameters. Anchor error adds inside the cost-error term; floating pre-round errors add separately.

A missing observation copies the previous g. It does not set W=0 or W=86400. Observed all-failed work has W=86400 and is a valid, distinct observation. The copied prior request must itself be retained and provenance-bound. A missing initial baseline cannot supply Wstar.

With offered_n=pending_n+g_n and 0<=placed_n<=offered_n,
 P_(n+1)=P_n+placed_n,
 pending_(n+1)=offered_n-placed_n
give exactly
 P_N+pending_N=P_0+pending_0+sum_(n<N) g_n.
This identity survives endogenous g and held-growth missing steps. With g in [500,1500], 26 requests total between 13000 and 39000; placement and pending determine their split. No fixed 26000 total may be assumed after replacing the former exogenous-1000 model.

These results support the proposed additional growth lemma. They do not establish a contraction of growth, traffic, spatial allocation, or population.

### 4.7 Projectability and concrete witnesses

The donor's F4 chain-rule necessity/sufficiency is correct for a local submersion, freely admissible first spatial jets and coefficients that descend to the retained variables. It explicitly excludes unconstrained transfer to constrained or hybrid domains.

F5 is correct for fixed linear retained coordinates, an open convex independent-coordinate domain and polynomial reactions, with simultaneous invariance under the entire coefficient family.

Required wording repair: include all allowed (t,x) and controls in that family, as the original RKTE source/03_closure.md explicitly does. Checking coefficient matrices only at a selected point is insufficient. For example R(t,(x,y))=(t y,0), M=(1,0) passes a Jacobian check at t=0 but x'=t y is not closed for t>0. The family over the full time domain forces retention of y.

The discrete condition M F_n=Fbar_n M and O_n=Obar_n M is exactly the right full-Q04 criterion. It assumes a fixed future-input law; stochastic evolution additionally needs fixed random state for a pathwise map, or the corresponding kernel-lumpability statement. “All fields read by the next update” is a safe sufficient implementation inventory, not a proof that an arbitrary summary is sufficient.

Latent rate, anchor, ordered observations, pending population, block-specific access, immutable baseline caps, cumulative use, clocks, routing accumulators and future-input identities must either be retained or proved derivable from retained fields. Equal final scalar observers do not imply continuation equivalence.

The reserve and time-order counterexamples are correct. Block-allocation wording needs one repair: equal vacancies alone do not give equal developable capacities. In actual rule_b (qim_luti.rs 523–535), weights are score*(vacancy+site_units). With equal vacancy 100, stock capacities (200,2000), sites (10,100), scores (3/4,1/4) and 100 arrivals, the unrounded allocation is (3300/53,2000/53), and largest-remainder integerization gives (62,38). Neither block needs a project. This contradicts the stated implication from equal vacancy alone.

Repair: specify equal vacancy AND equal site/developable capacity, for example equal stocks/capacities with sufficient vacancy. Then the claimed (75,25) versus (50,50) witness is valid and continues to disprove scalar-access sufficiency.

### 4.8 F9 duality, minimax factor and waiting occupation

The F9 positive-measure ambiguity proof is correct. For compact nonempty K, finite-dimensional V subset C(K,R) containing 1, continuous psi and mass N>=0,
 D_global = sup_matching_pairs |<psi,nu_plus-nu_minus>|
          = 2N dist_infinity(psi,V).
The upper bound follows from total variation <=2N. Hahn–Banach produces a norm-one annihilator; Riesz and the zero-mass condition give Jordan parts of mass 1/2, and scaling by 2N attains the lower bound. Positivity and the constant test are essential.

Two qualifications must remain explicit:
1. This supremum permits the common retained moments to vary. A fixed numerical moment fibre can have strictly smaller diameter.
2. It is sharp over the full positive-measure class, not automatically over reachable city trajectories or restricted smooth preparations.

Concrete fixed-fibre example: K={0,1,2}, V=span{1,x}, psi=x^2 and N=1. The best affine approximation v=2x-1/2 has error 1/2. The signed witness eta=(1/4,-1/2,1/4) has total variation one, annihilates 1 and x, and pairs to 1/2. Hence the global pair diameter is one. At the fixed observed mean x=0, the only positive probability measure is delta_0, so ambiguity is zero.

If a minimax estimation statement is added, its global absolute-error constant is N dist_infinity, not 2N dist_infinity. Any estimator gives the same estimate to the extremizing indistinguishable pair, so one endpoint error is at least half their distance. A best uniform approximant v supplies the matching upper bound through the known retained moments. Thus minimax error is half the pair ambiguity. No minimax factor error is present in the donor because it states the pair theorem, not a conflicting estimation theorem.

For an episode with ready time a and release d, the occupation
 psi_T(a,d)=max(min(T,d)-max(0,a),0)
equals the integral over t in [0,T] of 1_(a<=t<d), assuming the standard T>=0 physical horizon. At T=10, release times 1 and 9 with ready time zero give 1 and 9 vehicle-seconds, while both have final queue zero and departure count one. On this two-point space those terminal observers are constant; V=span{1}, dist=4 s and pair difference=8 vehicle-seconds. The counterexample is exact and sharp on that chosen space.

Episode measure mass counts weighted episodes, not necessarily unique residents or vehicles. Multiple visits/queues require persistent identities and disjoint accounting intervals. F9 does not by itself certify that a production ledger includes unfinished waiting or avoids duplicate charging.

## 5. Focused audit of new R04 routing theorems

### 5.1 Causal completeness — conditionally accepted

Theorem 1 is sound for the explicitly restricted departure-only law if:
- all path choices occur only at committed Offer callbacks;
- each Offer is exposed by heap closure or first-sink/transfer truncation;
- link costs change only at stored refresh times;
- prefix/zero-settlement semantics are half-open and consistent;
- only accepted output changes the accumulator; and
- per-cell crossing observation order is preserved.

An interior crossing then updates only pending statistics and cannot change a path or frozen cost before the next declared decision boundary. The enroute=true counterexample is valid: an interior link-entry decision can be skipped by a sink-only preview. The theorem does not prove the existing physical road-prefix implementation.

### 5.2 Partition/restart theorem — conditionally accepted with proof wording repair

The theorem carefully assumes the same physical event history, represented clock and arithmetic order. It therefore supports routing consistency conditional on those inputs; it does not establish universal cross-grid physical or bitwise equivalence. Complete modeled routing state plus an OD cursor counting times strictly before an unprocessed checkpoint is a valid restart premise.

Literal proof repair: an extra report endpoint does not necessarily leave all routing fields unchanged. Accepted prefix crossings before that endpoint update acc_sum and acc_n. What is required is that splitting a prefix concatenates the same ordered crossing observations, with the same per-cell arithmetic order, and creates no extra refresh/Offer/observer event. State that condition explicitly.

At a due event coinciding with an outer endpoint, the endpoint remains unprocessed until the next interval/resume, and stored cursors ensure one subsequent processing. Future-only OD rows are not a reconstruction of earlier diagnostic output.

For h=60 s, represented integer addition is exact over this horizon and 1440 refreshes in [0,86400) is consistent. For non-binary h such as 7.3, runtime refresh count must be derived from the stored represented event sequence; ceil(T/h) is the exact-real expression, not automatically the count of repeated rounded additions near an endpoint.

### 5.3 Route-work/storage envelope — must include omitted source terms

The search/refresh terms and FIFO premise are appropriate, and including S OD/access searches and a window-scan factor w was necessary. However, the claimed total routing increment in the reviewed R04 snapshot omits actual retained history and actual work visible in source.

(a) Crossing-accumulator work.
v1_qim_route.rs 590–601 loops over every accepted move, for all vehicle classes, and updates acc_sum/acc_n. Let E_obs be the number of such observed crossings. Add at least O(E_obs) to routing work. N counts car Offers only. Freight/bus may produce E_obs>0 even when N=0 and queues happen to be empty at every refresh, so the existing N/search and Q_k terms do not bound this work.

(b) OD history storage.
RouteState has od_times and od_rows (around lines 389–393); route_refresh appends a row for each reachable destination at each requested origin/time (around lines 508–519). Let K_OD be the number of scheduled sample times and B_OD retained rows. Memory needs O(K_OD+B_OD). Equivalently B_OD is bounded by O(S*D) for D destination links and the defined count of searches, with D<=L. With fixed graph, no car Offers and arbitrarily many requested OD times, retained rows grow while the stated M_route remains O(1). This is a direct counterexample to that storage envelope.

(c) Manifest-window storage.
If w is variable in the theorem, retained window lists need their actual total size W_win. The campaign's one-window case makes this constant per link, but the general storage statement must not drop that variable silently.

(d) Route-history/index work.
TripRoute records use BTreeMap, with entry insertion around line 576. Total map work can include O(N log(N+1)), not just graph-search work as graph size is held fixed and N grows. Hash-based path interning needs an explicitly expected/amortized assumption or a separate measured/bounded W_intern; a worst-case hash-table guarantee does not follow from “standard heap search.” Current path scanning also needs a bound on incumbent path lengths, not only on newly selected paths.

A safe accounting form is to retain the original search/refresh envelope and add E_obs plus explicit route-index/diagnostic costs. The memory envelope should include retained paths, scheduled observations, OD rows, window lists and enabled diagnostics. Optional src_enter/mov_diag work and storage may be separately declared if excluded from the core routing theorem, but total resource admission must count them.

These are complexity/accounting corrections, not a counterexample to causal departure routing. No new engine run is needed to establish the omission: the relevant loops and retained vectors are explicit in the source.

## 6. Implementation boundary and full-Q04 claim limit

Source-inspected:
- transfer::rate implements the fixed-alpha=1/2, theta=7200 baseline law and handles missing input by returning the stored rate.
- trajectory reconstructs the ordered recurrence, carries the anchor, and tests a paired difference majorant with additive tolerance 1e-14; it currently rejects missing service observations.
- Rule B weights by score times vacancy plus site capacity and integerizes through water filling.
- LUTI step checks placed+pending=offered and carries pending forward.
- Routing source retains refresh state, per-link accumulators, dynamic paths, trip history and OD output rows.

Derived but not implementation-verified here:
- the new calibrated service/growth parameters are consumed everywhere intended;
- the new physical routing clock is wired correctly;
- saved-state restoration includes every field affecting the next scientific transition;
- original objective/refinement/restart/resource predicates are enforced by actual consumers;
- any claimed arithmetic defect enclosure;
- full-Q04 scientific success.

A fixed nonnegative column-stochastic transfer is l1 nonexpansive by the triangle inequality and column sums. Comparing different state-selected transfers introduces (T-T_hat)s_hat and invalidates reuse of that bound alone. The donor already states this correctly.

The conservation identity is an accounting theorem, not an existence/convergence theorem for a city under continuing positive input. Finite completion can be judged by the predeclared full-Q04 gates without claiming global convergence.

## 7. Independent validation record

Nonmutating remote Python process 2737718 independently evaluated:
- the revised 43200 s calibration fixture and its parameter recovery error;
- ±14400/±7200/±3600 service responses;
- effective-observation threshold values;
- a rounded-quota threshold counterexample;
- a normal-input/nonexact-half subnormal counterexample;
- the unequal-developable-capacity block counterexample;
- the fixed-moment-fibre F9 distinction.

Process 2745964 used fractions.Fraction and asserted:
1. finite causal rational fixture;
2. four rate-majorant fractions and their P=106000 quota bounds;
3. 12/25/26 observation threshold arithmetic;
4. nominal and double-offset held-out response fractions;
5. ordered-memory counterexample;
6. exact three-point F9 signed-dual witness;
7. block-weight counterexample;
8. closed-loop derivative 3/2 despite direct beta=1/2.

All eight independent algebraic assertion groups passed. Process 2758448 evaluated the nonzero theta_g interval admitted by rounded growth targets and captured the later contract/source hashes.

These calculations validate the specified algebraic fixtures only. They neither exercise production Rust wiring nor certify transcendental-library error.

## 8. Finite resolution requested

Before the parent declares the theory loop closed:
- bind growth calibration to unrounded G targets and retain integer realization checks;
- correct R04 work/storage accounting and its report-partition proof sentence;
- incorporate the normal-half, equal-developable-capacity, F5-uniformity and generalized-alpha premises in the authoritative R05 copy;
- preserve the already-corrected stationary/one-step target, unit-specific tolerance and effective-observation contract distinctions;
- keep all implemented/full-city claims separate from the derived lemmas.

No additional generic mathematical audit loop is requested. The corrections above are concrete and finite. Full-Q04 acceptance remains unresolved until its implementation, scientific, provenance, numerical and resource obligations are actually satisfied.


## 9. Final correction verification and theory-audit closure

Final source read: 2026-12-04T10:08:04.520090+00:00. This section supersedes the unresolved-correction status in Sections 1–8 while preserving all original counterexamples and negative findings.

**Disposition: ACCEPT THE CORRECTED CONDITIONAL MATHEMATICAL THEORY. No blocking mathematical defect remains in the reviewed R04–R06 statements and calibration contract at the exact identities below. This is not implementation verification, a full-Q04 PASS, an empirical calibration claim or a global-contraction claim.**

### 9.1 Final reviewed identities

| Artifact under the active repository | Final independently measured SHA256 |
| --- | --- |
| docs/qim/q04_entry_closure/R04.md | 3dae9ac9bdb685ac99b23436359ff781bff238e2d3973637f614b1f1936702a2 |
| docs/qim/q04_entry_closure/R05.md | 08e3341cd39f5fd3149395a724806fed7fe07039d736bb07d73c6aa45891c181 |
| docs/qim/q04_entry_closure/R06.md | 4545689a3e56a1ce9f2e3956e89680d377a99e9426e85bd3fd6ef389502ea3a0 |
| artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json | 8cb1e040df5197012ea4aa9868300670326aa78f6e1213aa0481c16b5533421a |

Final reads used nonmutating remote processes 2772191, 2774744 and 2776987. The parent reported commit ea034e3c during the correction sequence; this reviewer did not run Git and bases the closure on the independently observed file bytes above. Subsequent changes require their own identity and disposition.

### 9.2 Corrections independently observed

The final contract explicitly:
- calibrates the stationary inner service propensity Phi/r0 and records the distinct one-step rates;
- calibrates growth using unrounded continuous G(W), with integer 1250/750 as realization checks;
- uses distinct rate, time, continuous-person and exact-integer tolerances; and
- requires 26 effective observations or failure of the memory premise, recording the mask, N_eff and product(1-alpha).

The authoritative R05 copy explicitly:
- generalizes alpha before using the half-life calibration theorem;
- requires both half-scaled operands to be normal for the exact-half arithmetic clause;
- quantifies F5 invariance over every allowed time, position and control; and
- specifies equal full developable-capacity multipliers in the block-allocation witness.

The preserved original RAW retains the original statements and provenance. The corrected copy identifies its integration changes. Historical theta=7200 fixtures are not relabeled as new theta=7200/log(3) production results.

Final R04 includes:
- ordered prefix concatenation instead of claiming accumulators never change at report endpoints;
- all-class E_obs accumulator work;
- OD schedule/result-row and window storage;
- optional diagnostic work/storage;
- ordered-map N log(N+1) cost;
- explicit route-interning work;
- P_scan, the sum of incumbent/static path lengths cloned/scanned; and
- L_scan, their maximum transient cloned length, in memory.

The last two terms address the same finite counterexample: a legal incumbent path may repeat a fixed small graph arbitrarily many times unless loop-freedom is separately required. Its clone and scan cannot be bounded by graph size alone. The final version makes neither assumption silently.

The final routing envelopes read:
 W_route =
 O((1+w)[R L + sum_k Q_k + P_scan
          + (N+S)(L+A)log(L+1)]
   + E_obs + N log(N+1)) + W_diag + W_intern,

 M_route =
 O(L+A+N+L_scan+sum_u ell_u+W_windows+K_OD+B_OD)+M_diag.

These are conditional finite accounting bounds. FIFO, valid half-open prefixes, deterministic heap closure, accepted-output discipline and the represented clock remain explicit premises.

### 9.3 Additional R06 proof checks

The continuous growth identification and integer +1 perturbation bound now have the correct premises. The pending/population identity and finite 500N-to-1500N total-inflow envelope follow by exact telescoping. Missing observations retain the prior initialized integer request; they do not manufacture a physical cost.

The Rule-B termination/cost proof is accepted with B denoting total stock blocks. Every nonterminal outer iteration disables at least one allowed site, so at most B+1 water-fill solves occur. Within one solve, saturation sets removed from the free set are disjoint. Consequently the repeated membership work is bounded by
 sum_i |free_i| |sat_i| <= B sum_i |sat_i| <= B^2.
Other scans contribute at most O(B^2) and remainder sorting O(B log(B+1)). Thus the conservative outer bound O(B^3+B^2 log(B+1)) and O(B) auxiliary storage are justified. This counts operations on bounded-width integers; overflow/admission correctness and floating ledger closure remain implementation obligations. The proof does not claim numerical exactness of f64 water filling.

R06's reuse theorem now treats F as a partial map on successful deterministic executions. Complete immutable input identity gives equal scientific outputs; resource-induced failure is a separate outcome and cannot be reused as success. Parallel arms are acceptable only with disjoint mutation and preserved deterministic inputs. Required independent-process checks cannot be replaced by cached output. This is the appropriate conditional statement.

### 9.4 Remaining conditions are implementation/scientific obligations, not an open mathematical repair loop

The following remain unverified by this audit: production parameter consumption; actual route-clock wiring; bounds on libm/arithmetic defects; complete checkpoint restoration; native growth/Rule-B input and ledger validation; numerical refinement/replay/restart; conserved fates and the correctly defined occupation objective; finite physical results and resource admission; and full-Q04 scientific gate success.

The derived finite bounds can now be carried into that implementation work with their assumptions intact. No additional generic theory audit is requested, and this independent mathematical review is closed at the identities above.
