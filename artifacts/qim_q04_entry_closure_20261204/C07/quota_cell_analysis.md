# Conditional quota-cell invariant and the first three v2 witness points

Status: a source-based mathematical construction and inspection of already recorded native results. No new physical process, build, scientific backend, code change, model change, or gate evaluation was run for this note. It does not declare v2 success or failure. The frozen late window remains n = 10, 11, 12, with the original strict effects and both saved-input grids.

## 1. Recorded observations

All rows below are from campaign_v2/witness_h1a1/epoch_n/receipt.json and its bound checkpoint/manifest. P = 103000; the declared work and school aggregate quotas remain 40000 and 5150. The requested service quota q is the native transfer quantity; it is not the number of actual integer persons reported by the physical engine.

| n | latent rate | requested q | actual SERVICE | actual WORK | total persons requested | road vehicles offered | Y, vehicle seconds | service cost, seconds |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0.15 | 15450 | 15450 | 40009 | 60599 | 109308 | 2132040.4127534474 | 920.5412990805521 |
| 1 | 0.15010530276945408 | 15461 | 15467 | 39989 | 60612 | 109326 | 2012973.0996739618 | 912.5192756763536 |
| 2 | 0.15018090469520134 | 15469 | 15463 | 40007 | 60619 | 109338 | 2410140.4642999764 | 939.4605710590241 |

Y is the sum of columns 2 and 3 of the three road_ledger_by_class rows. The displayed scalar is the producer's binary64 diagnostic; the acceptance consumer sums the six original leaves as exact dyadics. Source hold (column 4) is separate.

The fixed H0 baseline has Y0 = 2667254.4423444113; fixed H1 has Y1 = 2132040.4127534474. Hence n1 lies below Y1, while n2 lies between Y1 and Y0. These are individual early observations, not the frozen late-window predicate. No monotonic continuation follows from them. The q values already change at both transitions, so the single-cell stopping condition below has not been certified for v2.

## 2. Why more offered vehicles need not imply a larger Y here

The native systematic sampler (v1_qim_engine.rs:50-69) assigns each ordered mass m_i the integer floor(C_i + 1/2) - floor(C_{i-1} + 1/2), using a compensated cumulative sum. It samples eligible car outward legs across calendar order, then samples extra occupancy; internal and unsupported streams have their own ordered sampling (1111-1234). Purpose groups interleaved within these streams do not each receive an independent round(total-purpose-mass).

The factorized calendar visits home, purpose, destination and mode in fixed order, with continuous mass depending on home share, purpose quota, destination weight and mode share (v1_calendar.rs:74-119). A changed service quota can therefore shift the cumulative rounding residual seen by later work legs, even though the declared work quota stays fixed. The actual work counts in the table exhibit that effect at the aggregate level. These counts do not imply a violation of the original continuous assignment capacity condition.

For each integer car-leg count v, the sampler places departures at u = (k + phase)/v before applying the inverse departure profile (v1_qim_engine.rs:1136-1170). Changing v can move existing sampled departure times; the resulting experiment is not a pointwise addition of trips at otherwise identical times and ODs. Actual service requests even decrease from 15467 to 15463 while requested q increases by eight. Thus aggregate road offers alone do not establish a monotonicity theorem for Y.

This identifies a supported mechanism class, not a causal attribution of the observed Y drop to a particular OD or departure change. No OD-specific counterfactual was run.

## 3. The complete physical input behind a quota cell

Restrict to the frozen witness: fixed P, stock, home masses, physical infrastructure h, full destination choices, mode/occupancy rules, departure/return profiles, freight law, multimodal topology, physical initial-state law, engine, observation configuration and grid. There is no growth or choice-learning step. Let K denote all of this fixed structure and its native ordering/canonical representation.

Define Q(r) using the actual native expression (P*r).round(). The declared service total is d(r) = min(Q(r), J - S), with integer stock J and rounded mandatory school quota S. Keep Q itself in the state, even in a capped regime: the calendar config and stationary cohort gaps depend on requested Q, not only on realized d.

Inspection of transfer_q04 gives the following physical dependences:

- target service total d; fixed rounded work and school totals (transfer.rs:228-239, 290-295);
- config[1] = (S + Q)/P (366);
- the full home stationary-gap flag, determined by requested/realized integer totals (347-351);
- exact preserved mode shares, profile content, home/destination support and destination-choice weights, with deterministic index remapping and sorting (271-346).

Unrounded rates and continuous residuals enter the transfer report and full_q04_response metadata. The witness applies native transfer to a clone of the prior manifest, writes response metadata to MM, reseals, and starts a physical day (full_q04.rs:1110-1195). MmIn's dynamic fields are manifest_static_identity, rules, nodes, xy, walk, bike, doors, service and closures (v1_qim_mm.rs:133-145). It does not decode full_q04_response; MM identity is reported/bound but is not a demand or route seed in that source.

Consequently, after fixing and checking canonical K, the physical input can be represented as S_h(Q;K). The assertion required for a concrete certificate is full native manifest equality after transfer/reseal plus equality of every decoded MM physical field and all other physical configuration. Equal aggregate service quota alone is not the certificate. One must also check transfer success and canonical idempotence; no hidden order, profile, cohort-gap or metadata-to-physics dependence may be omitted.

This is a physical equivalence statement, not byte identity of the complete MM/receipt/checkpoint: those include changing latent response and provenance. It also does not relax the frozen producer's memoization rule, which requires exactly unchanged latent-rate bits plus its complete identity/transfer guards. A latent rate moving within a physical quota cell does not authorize cached positive campaign days.

## 4. Conditional absorbing-cell theorem

Write the service target as

    Phi(C) = r0/2 + r0 / (1 + exp((C - Cstar)/theta)),
    r_next = (1-alpha)*r + alpha*Phi(C).

Rates and alpha are dimensionless; C, Cstar and theta are in seconds. Nominal witness values are r0 = 0.15, alpha = 0.5 and theta = 7200/ln(3) seconds. The native source uses a stable logistic evaluation. Let C_h(q) be the native all-requested service cost produced by the complete input S_h(q;K), and T_h(q) = Phi(C_h(q)).

In real arithmetic, define I_q = [(q-1/2)/P, (q+1/2)/P), intersected with the admitted rate interval [r0/2, 3*r0/2]. Suppose at n:

1. r_n and T_h(q) both lie in I_q;
2. every transfer along the interval joining these endpoints succeeds and produces the same complete S_h(q;K);
3. the physical day and cost readout are deterministic on that complete input, with the fixed law/configuration/engine/grid.

Then all subsequent requested quotas, complete physical inputs, costs, actual purpose/vehicle counts and Y remain equal to those for q. The latent rate still changes according to

    r_(n+k) = T_h(q) + (1-alpha)^k * (r_n - T_h(q)).

Proof: an affine convex combination of the endpoints stays in their interval; hence Q stays q. Full input equality gives the same C and T at the next step. Induction proves invariance; the displayed real recurrence follows by subtracting T. This is a conditional local invariant, not a claim that every finite-quota trajectory converges or remains in one cell. Q alone is not a Markov state: the next crossing also depends on the current latent r.

For an implementation certificate at the actual alpha = 0.5, use native Q and native T values, not a decimal approximation to a boundary. In the positive normal rate interval, multiplication by 0.5 is exact. Correct rounding of the midpoint cannot leave the interval between two representable endpoints. Native positive multiplication P*r and round are monotone, so equal native endpoint quotas imply equal quotas for all intermediate representable rates. This proves the binary64 invariant under the same full-input conditions without assuming the native exp result equals the exact real logistic. The exact geometric formula above describes the real recurrence; it is not asserted bit-for-bit for rounded repeated updates.

If service requests are absent, native update_rate preserves the prior rate and records a missing observation; that is a separate trivial case. The present witness has observed service requests. This lemma does not apply unchanged to growing city trajectories or changing destination choices.

## 5. A sufficient stopping certificate for the existing effect gate

The original effects consumer uses n = 10,11,12, exact dyadic waiting sums, and exact integer service/vehicle interactions (full_verify.rs:1108-1147). If H0A0, H0A1 and H1A0 retain their own initial physical inputs, write D1 and V1 for the fixed H1 actual service and road-offer counts, and Y0,Y1 for the fixed H0/H1 waiting values at a specified saved-input grid. At the common H0 anchor, the nominal native update is exactly the r0 fixed point; the complete producer reuse guard must still be satisfied.

Under those fixed-arm identities, the existing late predicates are exactly

    mean_late(D_H1A1) > D1,
    mean_late(V_H1A1) > V1,
    Y1 < mean_late(Y_H1A1) < Y0,

together with initial Y0 > Y1. These inequalities are a rewrite of the frozen gate, not additional thresholds. The native consumer should decide them without division, using integer/dyadic sums.

If an absorbing complete-input cell is certified at or before n10, its constant actual D,V,Y determine every late term. D <= D1, or V <= V1, or Y <= Y1, or Y >= Y0 is then a sufficient proof that the existing positive effect gate cannot pass on that grid. Equality is failure because the frozen signs are strict. If the invariant begins at n11 or n12, include already observed late terms and only multiply the remaining constant value by the number of unobserved terms.

The latent trajectory uses the original campaign grid. Finer effect runs evaluate the same saved inputs; they do not redefine the feedback map with fine-grid costs. An invariant of the coarse trajectory can fix future saved inputs, but each grid still has its own Y0,Y1,Y and required validation. Failure of a required grid proves failure of the conjunction; positive certification still needs both grids and all original process, fate, refinement and restart obligations.

No such stopping certificate has been established for the present v2 n0,n1,n2 records. Their inputs and q differ. Early movement below or inside the band cannot replace the prescribed late window.

## 6. Useful optional native diagnostic; not executed

A small read-only Rust diagnostic could import the unchanged full_response and transfer implementations. For an actual saved checkpoint it would compute native T and the endpoint Q values, apply native transfer/reseal to scratch clones, and compare the complete manifest plus decoded physical MM/configuration. It would report ABSORBING_INPUT_CELL only after all these conditions hold; otherwise NOT_CERTIFIED.

A finite-horizon extension could cache only already observed, fully identical physical input keys and native C,D,V,Y records. It would advance the latent scalar using the same native function, reconstruct the next complete input, and stop at the first unseen or unequal input key with UNRESOLVED_NEW_INPUT. This can diagnose an observed-cell trap or finite return itinerary without running a new physical day. It cannot silently treat q equality as full identity, assume a monotone Y(q), or substitute predictions/copies for required positive actual-process evidence. A union-of-cells bound is valid only when every reached cell and transition is certified; different cells failing different inequalities do not imply their average fails any single inequality.

## 7. Relation to the preserved v1 proof and provenance

The existing witness_deadzone_analysis/DEADZONE_PROOF.md, result.json and check.rs are unchanged and separately pinned in provenance.json. That v1 proof checked its own native rate interval and complete manifest invariance, not merely round(P*r). Its failed interaction verdict is preserved. V2 changes the common bottleneck end time prospectively and has different observed costs and quotas, so the v1 deadzone conclusion is not transferred to it.

provenance.json contains full source SHA256 pins, frozen v2 contract identity, the three native observation records and source identities, baseline references, and the prior v1 proof identities. Mathematical statements are explicitly conditional; no new numerical certificate or late verdict is claimed.
