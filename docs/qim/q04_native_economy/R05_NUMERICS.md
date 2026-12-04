# R05 numerical supplement — Certified all-window counting

Exact reference for sorted nonnegative finite times t_j, rate q>=0 and integer allowance k>=0:
d=fl(t_b-t_a); p=fl(q*d); cap=fl(p+k); lim=fl(cap+eps);
violation iff exact integer n=b-a+1 converted to f64 is >lim;
reported value v=fl(n-cap) only on violations. eps is the represented literal 1e-6.
Require m<2^53, exactly represented k, round-to-nearest binary64 with gradual underflow and no expression contraction. All accelerated bounds must remain finite; otherwise use the direct evaluator. Signal-controlled approaches retain the existing periodic-green loop, not an unvalidated antiderivative replacement.

Write D(op)=next_down(fl(op)) and U(op)=next_up(fl(op)). Every bound below is evaluated outward at EACH operation, not only the final expression. For nonnegative upper bounds always use U. Let u=2^-53, eta=2^-1074 and T=U(t_last-t_first). Set
e1=U(U(u*T)+eta);
Dmax=U(T+e1);
e2=U(U(u*U(q*Dmax))+eta);
Pmax=U(U(q*Dmax)+e2);
e3=U(U(u*U(Pmax+k))+eta);
Amax=U(U(Pmax+k)+e3);
e4=U(U(u*U(Amax+eps))+eta);
Bcap=U(U(U(q*e1)+e2)+e3); B=U(Bcap+e4).
For finite IEEE results, |fl(x)-x|<=u|x|+eta. Applying this to each reference operation gives |lim-[q(t_b-t_a)+k+eps]|<=B. Multiplication propagates subtraction error by q, followed by the three new rounding errors. The displayed intermediate magnitude bounds justify each e_i. q=0 and T=0 are included; conservative eta inflation is harmless.

## Score enclosure

Compute s_j=fl(j-fl(q*t_j)). The exact represented-input score z_j=j-q*t_j is enclosed by
p_j^-=D(q*t_j), p_j^+=U(q*t_j),
z_j^-=D(j-p_j^+), z_j^+=U(j-p_j^-).
Let delta=max_j(0,U(s_j-z_j^-),U(z_j^+-s_j)).
Then |s_j-z_j|<=delta. Put R=U(B+U(2*delta)).
The exact signed implementation margin M_ab=n-lim obeys
|M_ab-[s_b-s_a+1-k-eps]|<=R.

Form c^-=D(D(1-k)-eps), c^+=U(U(1-k)-eps).
For each b:
L_b=D(D(s_b+c^-)-R), H_b=U(U(s_b+c^+)+R).
If s_a<L_b, the approximate margin exceeds R, hence M_ab>0.
If s_a>=H_b, it is at most -R, hence M_ab<=0.
Every a with L_b<=s_a<H_b is evaluated by the original operation sequence.
These three cases partition the candidate indices exactly, with strict boundaries as written.

Insert b before querying (a=b is a valid window). A coordinate-compressed Fenwick multiplicity tree counts inserted s_a<L_b. An ordered map from score to list of inserted indices enumerates ONLY the ambiguous interval. Do not scan uninserted compressed coordinates and claim output-sensitive work. Normalize score and threshold signed zero to +0 for ordering; reject NaN/nonfinite acceleration. Count in checked integers.

## Exact maximum field

Let c0^+=U(1-k), e5=U(U(u*U(m+Amax))+eta),
Rv=U(U(Bcap+e5)+U(2*delta)).
The reference v=fl(n-cap) satisfies |v-[s_b-s_a+1-k]|<=Rv.
Maintain best, the exact maximum of previously directly evaluated violating values, initially +0.
For any endpoint with positive violation count, evaluate one minimum-score pair directly and update best.
If U(U(s_b-s_min+c0^+)+Rv)<=best (with each add/sub outward), no pair at this endpoint can improve best.
Otherwise form Q_b=U(U(U(s_b+c0^+)+Rv)-best) and evaluate all inserted scores s_a<Q_b using the original predicate and value.
For omitted s_a>=Q_b, v<=s_b-s_a+1-k+Rv<=best. Thus all omitted pairs are incapable of changing the maximum. The threshold can be formed once using the current best; later increases only make the candidate set conservative. Duplicate evaluations between classification and maximum are allowed but counted.

The final integer count and worst positive f64 value are therefore identical to the direct reference under the acceleration assumptions. Reduction order of finite maxima and integer counts is immaterial; physical floating sums are not parallelized.

## Cost and finite domain

Precompute/compress in O(m log m), then O(log m) insert/count per endpoint. Ordered-map enumeration is O(log m + returned indices). Total O(m log m+K_class+K_max), O(m) memory. K_class and K_max count actual direct pairs including repeats. Either may be Theta(m^2): this is an adaptive bound, not unconditional subquadratic complexity. For margin-separated compliant streams all pairs can be certified without quadratic evaluation. Signalled checks and legacy storage checks retain their separate costs.

Example q=k=1, times (0,1/4,1,5/4) gives scores (0,3/4,1,7/4): six violating pairs, maximum7/4 and no violating singleton. A sequence t_j=j/q has tied scores but excess0, separated from eps; ties alone need not force fallback. Times near t_1=1-eps require the exact fallback: cap+eps can round to the same integer as n.

## Implementation obligations

Keep separate floating statements, no mul_add/fast-math. Test bound finiteness, empty/unary, q=0, repeated times, large time offsets, ULP perturbations near the threshold, and exact worst-value bits. Preserve signal loop and source/storage exclusions. Report direct candidate counts as resource diagnostics outside the historical result object. Independent Python is an explicit oracle, never the production runtime.
