# Mathematical note: real affine maps and native rounded maps

This note clarifies the notation used in README.md. It does not alter cycle_check.rs, the selected interval, the physical campaign, or any acceptance criterion. Its numerical interval certificate remains pending the central execution.

## 1. Constants and two distinct maps

Let C_A and C_B be the service costs recomputed by the unchanged native purpose_cost function from the actual epoch3 and epoch4 access ledgers. Let

    T_A = native_service_propensity(C_A, frozen_Params),
    T_B = native_service_propensity(C_B, frozen_Params).

For this analysis, each T is the exact real value represented by the returned binary64 number. This is not a claim that the native exponential/logistic evaluation equals an ideal real transcendental evaluation. No such equality is required to analyze the native feedback.

Define the real affine comparison maps on real arguments by

    f_A(x) = (x + T_A)/2,
    f_B(x) = (x + T_B)/2.

Define the actual native maps on admitted binary64 arguments by

    Fhat_A(x) = RN(x/2 + T_A/2),
    Fhat_B(x) = RN(x/2 + T_B/2),

where RN denotes the native correctly rounded binary64 addition. Division by2 is exact for the positive normal values in this witness. The unchanged update_rate implementation has alpha=0.5, so these are its actual operations.

The two compositions must be distinguished:

    g = f_B composed with f_A,
    Ghat = Fhat_B composed with Fhat_A.

Only the real composition has the literal affine equality

    g(x) = x/4 + T_A/4 + T_B/2.

The native composition Ghat is not written as that affine expression without an explicit rounding defect.

## 2. The certificate uses native endpoint inequalities

Let a_lo be the exact binary64 checkpoint value r3. Let a_hi be the binary64 value computed by the diagnostic as a_lo + 2^-18. The actual endpoint bits are retained; the proof does not depend on displaying a decimal approximation.

Construct

    b_lo = Fhat_A(a_lo),
    b_hi = Fhat_A(a_hi),
    A = [a_lo,a_hi] intersect binary64,
    B = [b_lo,b_hi] intersect binary64.

The diagnostic checks the actual native quota map Qhat, including the rounded product P*x:

    Qhat(a_lo) = Qhat(a_hi) = 15465,
    Qhat(b_lo) = Qhat(b_hi) = 15462,
    a_lo <= Fhat_B(b_lo),
    Fhat_B(b_hi) <= a_hi.

Native positive multiplication, round(), and midpoint addition are monotone. Thus the quota is constant throughout each representable interval, Fhat_A(A) is contained in B, and Fhat_B(B) is contained in A. These implications use native endpoint comparisons, not the real affine center or an approximate slope.

This scalar enclosure is joined to the physical statement through the unchanged transfer source: at fixed canonical witness structure, every rate-dependent physical manifest field factors through Qhat. The candidate is uncapped, fixed-population, and has fixed home, choice, mode, profile, stock, road, MM law, initial-state and execution configuration. Four native endpoint transfer/reseal reconstructions must reproduce the entire actual opposite-phase manifest and decoded MM physical fields. Metadata identity/response differences are retained as provenance and excluded only from the explicitly justified physical projection.

Endpoint reconstruction alone would not prove constancy for an arbitrary nonlinear manifest generator. The source-specific factorization through Qhat is an essential premise. Frozen deterministic physical-day semantics on each complete input is also a premise.

## 3. Real phase centers and the native error enclosure

The real two-step map has derivative1/4 and fixed point

    a_star = (T_A + 2*T_B)/3.
    b_star = f_A(a_star) = (2*T_A + T_B)/3.

These are real numbers formed from the native T constants. Values printed by the diagnostic for these centers are binary64 approximations and are not used in any endpoint inclusion predicate.

Write

    Fhat_A(x) = f_A(x) + e_A(x),
    Fhat_B(y) = f_B(y) + e_B(y).

All relevant midpoint values lie safely inside the binade [1/8,1/4), as established from the actual endpoints. Its binary64 spacing is 2^-55. Hence each correctly rounded midpoint has

    |e_A| <= epsilon, |e_B| <= epsilon, epsilon = 2^-56.

The exact real identity for the native two-step defect is

    Ghat(x) = g(x) + e_A(x)/2 + e_B(Fhat_A(x)),

so its magnitude is at most3*epsilon/2. For a_{k+1}=Ghat(a_k),

    |a_k-a_star|
      <= 4^-k |a_0-a_star| + 2*epsilon*(1-4^-k).

For b_k=Fhat_A(a_k),

    |b_k-b_star| <= |a_k-a_star|/2 + epsilon.

Both phase subsequences therefore approach the respective real centers to an enclosure of one ulp, 2^-55. This is an arithmetic comparison bound for the native target constants. It is neither an error bound to the ideal real logistic model nor a substitute for the full-city numerical refinement gate.

## 4. Eventual exact native cycle is a separate finite-order argument

The one-ulp enclosure alone does not prove an exact cycle. A separate argument does:

Ghat is a monotone self-map of the finite ordered set of binary64 values in A. If Ghat(a_0)>=a_0, its forward sequence is nondecreasing by induction; if Ghat(a_0)<=a_0, it is nonincreasing. It is bounded in A, so after finitely many steps it becomes exactly fixed under Ghat.

Let that value be a_hat_star and let b_hat_star=Fhat_A(a_hat_star). Then

    Fhat_B(b_hat_star) = a_hat_star

bit for bit. Since Qhat is15465 on A and15462 on B, the two sets are disjoint and the one-step native rate cycle has minimal period2. The diagnostic's optional scalar iteration can exhibit a fixed-bit pair within512 two-steps; failure to find it within that diagnostic limit would not disprove the finite-order theorem.

The physical input sequence has period2 from entry into the certified A/B itinerary, even while the latent phase rates are still moving. This distinction is the intended explanation: convergence of each phase subsequence to a two-cycle, rather than convergence of the one-step rate to a single fixed point. It is a local statement and does not assert global attraction, a unique city equilibrium, or a general cycle for arbitrary cells.

## 5. Unchanged scientific boundary

The observed input repetition through n8 is separate from successful execution of the interval diagnostic. Even a valid local two-cell certificate does not replace the actual n10–12 evidence, saved-input2.5s runs, exact interaction/relief signs, fate and numerical checks, independent processes, restart, or resource gates. It authorizes no extra producer memoization and declares no Q04 verdict.
