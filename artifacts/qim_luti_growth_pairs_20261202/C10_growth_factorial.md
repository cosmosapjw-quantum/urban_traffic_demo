## Direct and spillover effects for two assigned Valley blocks

One common simulated Valley weekday (seed 7) precedes all four arms. In the next growth step there are 200 would-be migrants, 100 independently assigned to block A (64) if its factor is on and 100 assigned to block B (146) if its factor is on. The remainder are pending outside the city and generate no trips. No construction is permitted. Arms have identical inherited transport policy and service. Their resident counts and day calendars can differ. This is an intervention on adding residents at each block with the other block held at the specified level. It is not a relocation at constant total population. Each origin score averages over persons requested by the regenerated calendar, including zero for noncompletion. The city mean weights origins by their own arm's requested mass. Thus the city contrast includes composition, and even an origin contrast need not compare the same passengers.

For an observable Y denote the four outcomes by Y00, Y10, Y01, Y11 in the order neither, only A, only B, both. The A effect with B off is Y10−Y00; with B on it is Y11−Y01. The B effects with A off and on are Y01−Y00 and Y11−Y10. Their interaction, (Y11−Y01)−(Y10−Y00), is also the difference of the two B effects by expanding the products of signs. This is an exact finite contrast of the specified deterministic simulations. It does not require independence of the two origins or a linear response assumption. Positive and negative values refer to a bounded accessibility score whose larger values are better.

Run factorial.sh with its three documented paths to reconstruct all four intervention inputs and complete days. The shell harness checks the shared seed inputs, treated stocks, pending counts, bound multimodal input and complete day horizon. Then evaluate the four native ledgers:

```sh
f="$FOUR_ARM_OUTPUT"
target/release/metroflow-qim-access-audit factorial 64 146 \
    "$f/neither/access_1.json" "$f/only_a/access_1.json" \
    "$f/only_b/access_1.json" "$f/both/access_1.json"
```

The native evaluator checks the intrinsic full-ledger invariants, positive total requests, equal cost scale, horizon, budgets and origin keys. It additionally verifies unchanged non-target residential stocks and the two-factor crossing of the target stocks using the access rows. Supplying the same arm in the wrong slot fails these checks. A target with zero requests has a null score; only contrasts that require that score become null. The four-arm inputs and bindings remain necessary evidence for attributing the contrast to the fixed assignments. These results concern one simulated day, one choice of A and B, fixed arterial-high transit and an intervention of 100 residents per activated site.

| Outcome | A with B off | A with B on | B with A off | B with A on | Interaction |
|---|---:|---:|---:|---:|---:|
| Request-weighted city | −0.001356 | +0.000525 | −0.001012 | +0.000869 | +0.001881 |
| Origin 64 | +0.007913 | −0.002177 | +0.005029 | −0.005060 | −0.010089 |
| Origin 146 | −0.004543 | +0.002829 | −0.002693 | +0.004679 | +0.007372 |

The signs reverse with the other site's assignment for all three observables. Origin 64 has 629, 689, 630 and 687 requested people in arm order; origin 146 has 666, 663, 724 and 725. Exact rational evaluation of the four weighted city means from the emitted binary64 origin scores, and of the five contrasts per outcome, agrees with the native 27 reported score/contrast values to a maximum absolute difference of 1.89×10⁻¹⁶. To repeat the independent test, run `python3 check_factorial.py FOUR_ARM_OUTPUT C10_factorial.json` from this artifact directory. Swapping the 10 and 01 input files was rejected by the native factorial design check.
