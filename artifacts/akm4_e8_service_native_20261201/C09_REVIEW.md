# C9 independent implementation review

Verdict: Looks good for the explicitly scoped research-branch delivery. No unresolved P0/P1/P2 blocker. This does not accept E8, the final common model, a main merge or release.

Reviewer: native independent agent /root/service_proof_review, 2026-12-01. Parent records the returned review here. Reviewer did not execute tests, edit sources, commit or push. Reviewed baseline 4a49adb4390e70dfa06084a58fe91ba2f230793b to C5 30ca18ecd45710177861247100116d6f1ddca597, then the concrete C8 correction above C7 d441a2c0ceef248b9a20d16cce11835c61e05ca5. The final correction is now committed in C8 3dedc818ffc4578e8efb29dd23db34500e4a8e90. Parent verified the reviewed source hashes against the working tree.

## Findings and resolution

1. Initial performance scope: per-service Scratch initialization differs from candidate reuse within one Road step. Resolved by preserving the initial run, adding a separately labeled reuse run, and withholding production adoption.
2. Traversal scope: both measured kernels have five passes, while trace-disabled production has four. Resolved by explicit scope qualification and no full Road/city performance claim. No additional benchmark expansion is a closing requirement.
3. No remaining correctness blocker found in the reviewed implementation. No style-only follow-up is required for delivery.

## Traced behavior

Release cache module/helper, scratch parameters, extra budget charge and cache trace field are removed by cfg(test). Default step has no dictionary scan or cache-selection branch. Release consumers call original served_parts in the original order. Shared physical calculations, rounded-product/filter order, remainders, events and ledgers are preserved. This proves the inspected source behavior; it is not a claim of release binary byte identity or measured performance identity.

Test-only cache values are rebuilt for the current exact fraction. Borrow lifetimes prevent scratch overwrite while the view is live. The 16384-byte experimental charge remains outside source-reserve min/credit. Three physical arms compare raw/default, dictionary/default and dictionary/explicit-cache state and event bits.

K06 independent brute enumeration retains every mass/mask/capacity point and derives prefix maxima from enumerated allocations. AVX2 runtime detection gates initialized eight-i32-lane loads/stores, bounded arithmetic is within 0..9, and Rayon visits independent blocks with integer reductions. Top-k subset, strict-lag and overflow checks are actual execution paths. Frontend remains subprocess dispatch.

## Exact reviewed sources

| Path | SHA-256 |
|---|---|
| crates/metroflow-rust/src/v1_road.rs | 963fee424678ef820f34dd96338deb21cc9c1364ccca5145231ccf831b5d4ddf |
| crates/metroflow-rust/src/v1_served_view.rs | 7ce3914ac69f96d0c2f7f5166f4fc53f5468a3439198507914d3489b10e29caf |
| crates/metroflow-rust/src/v1_served_view_tests.rs | e7a70c3f27fd49ed11492e8199d65a588598c7b75381fb2258b17cc8b80e767e |
| crates/metroflow-rust/src/v1_served_view_bench.rs | 41936f5ef19d54da3373a41670445478e50e65c7746a5a7ee2ffca660247a21a |
| crates/metroflow-headless/src/k06_audit.rs | 6dbdf38b580a4e2c025e9c4bce7aec88325f9477f96c9764be82170977e3bbca |

## Execution evidence and limits

Parent subsequently observed C08 no-default-feature check and production release build exit 0, C09 core regression 360 passed / 3 ignored, final release service test 5 passed / 1 ignored, and fresh frontend/native exact bytes. C06 headless 223, control 26, frontend 18 + 2 subtests remain applicable because their sources did not change. Two existing ignored core tests remain unexecuted; the new ignored benchmark was explicitly run in six fresh processes.

Scope is finite audit and exact service experiment. No independent full city solver, original frontier retry, full workspace CI, release or main merge. Review and proof gates pass for the authorized research delivery; final backup restoration and exact duplicate cleanup remain C10 post-push actions. No recursive reviewer tree or further audit cycle.
