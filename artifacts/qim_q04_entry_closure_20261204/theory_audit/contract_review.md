# Independent full-Q04 contract audit — first frozen snapshot

Status: MUST_FIX_BEFORE_NEW_OUTCOMES. This is a source/contract audit, not a campaign or implementation acceptance. Reviewer performed no builds, source edits, physical runs or Git publication; only this owned review file was written at the integrator's explicit request.

Repository: /home/cosmosapjw/metroflow_q04_entry_closure_20261204. HEAD observed cf385d7dc0f1fe5ba48355e954c95de965902e50. Reviewed contract: artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json, 175 lines, SHA256 84bd520d71b611e2e5a5a7159bce0865b6e7b955fc6f368235d452d05b878654. Findings below apply to this snapshot; suggested repairs are not marked verified merely because they were proposed in conversation.

Authority read directly: docs/qim/PLAN.json v1.2.0; docs/qim/RESEARCH_SSOT_KO.md; AGENTS.md; original PRD blob f8cc371410ca0e24b0947cda3d6772787efddc7a; spec blob 626b78acad7cafe1f3eadb8166bffb98550e0172; constitution blob 7c78e214c9558bcb1023854e55025f1c554aadee; R01/R02 and the newly written R04. Source locations below are relative to the repository.

## Must-fix findings

1. **Growth calibration is not specified.** Contract lines20–21,33–59 calibrate only the discretionary-service response while residential inflow is an imposed1000. The growth target at line59 is an accounting identity, not calibration of a growth relation. Source qim_luti.rs:12–14,33–50 separates exogenous in-migrants from B housing allocation; transfer.rs:387–392 updates the service rate only. Minimal remedy: identify the precise growth response and synthetic growth targets, then exercise its requests through actual capacity-constrained B allocation and pending recurrence. No empirical-data calibration or global economic model is necessary. Integrator's proposed own-prior WORK-cost-to-requested-inflow sigmoid substantively addresses this gap in principle; its implementation and frozen contract remain unverified in this snapshot.

2. **The numerical matrix omits literal inherited obligations.** Contract lines137–152 names5/2.5/1.25 and unspecified replay/original pairs, but PLAN.json:25–82 requires3 actual independent full-day5s processes;10/5/2.5 refinement; Valley/River28800s with bins0..7; Coastal43200s with bins0..11; car outward/return release-to-completion and road-offer-to-exit means; outward defined in both; other means NA only when both empty; malformed/one-empty FAIL; complete ordered hourly sinks; denominator same-input dt5 FULL-day sum of vehicles offered; checkpoint28800s and fresh resume86400s. Tolerances are max(1s,0.02*finer mean) and0.02 of that denominator. Existing adaptive verify.rs:55–162 has one replay only, so it is not automatically the3-process protocol. Preserve the existing quantitative contract explicitly for new final inputs, while distinguishing their changed population/model from historical100000-person acceptance.

3. **New-law scientific witness needs its own numerical and restart coverage.** The infrastructure witness uses anchors+dynamic departure routing; the long-city campaign uses fixed routing. Contract final_cities and generic restart text do not identify which witness arm/epoch/new routing state must be replayed/refined/restarted. Moreover, passing travel-time means and aggregate curves alone does not establish the signs of small relief/rebound/factorial effects: historical gridrank/nodewait records already showed objective reversals despite passing those means/curves. Minimal remedy: enumerate the new-law witness matrix and retained route-state comparisons, and freeze a finite-grid stability test of the actual witness inequalities, including the exact frozen slow history/input used. Reject sign reversals or undefined effects. R04 now calls for new-law validation, but the machine contract must require it too.

4. **The witness outcome Y is not an executable existing metric.** Contract line128 says transport travel+waiting and source hold separately. In v1_qim_road.rs:346–349, class ledger is [born,sink,source_wait,node_delay,hold]; gridrank.rs:368–378 computes wait_vehicle_s=sum(class[2]+class[3]), with class[4] transfer hold separate. It does not include free travel. Minimal remedy: pin exact arithmetic, field mapping, class set, units, horizon and unfinished convention. Integrator's proposed Y=sum(class[2]+class[3]) with hold[4] separate fixes the semantic mismatch if recorded before outcomes. Do not describe that waiting-only quantity as travel+waiting.

5. **Calibration targets and trajectory initial conditions need exact meaning.** At offsets +/-7200 and theta7200/ln3, the sigmoid target Phi/r0 is1.25 or0.75; with alpha0.5 and r=r0 the first updated rate is1.125 or0.875. Contract lines37–39 currently call these merely response targets. Name Phi explicitly and identify the fixed-cost relaxation half-life separately. Pin Cstar/Wstar, the checkpoint/source hashes and common initial latent/realized rates before outcomes. Contract witness epochs12 with initial index0 and late window10,11,12 must explicitly mean an initial day0 plus12 updates (13 day indices), not12 total days. A baseline must be a named, completed, same-law preintervention source; never pick or recenter it after inspecting outcomes.

6. **The26-step memory explanation requires observed-update counting.** Contract line23 permits missing observations to freeze the rate, whereas line81 uses a26-update decay factor. A frozen step has coefficient1, not1-alpha. Require26 effective observed updates or compute and report the exact retained coefficient product, and fail the declared horizon criterion if its premise is absent. This is only direct retained-rate memory, not decay of a perturbation through endogenous city costs. Source transfer.rs accepts None by freezing; current trajectory paths may reject missing observations earlier, so the chosen new behavior must be explicit rather than assumed.

## Additional implementation blockers, distinguished from theory defects

The proposed anchors+dynamic law is not executable in the current engine: v1_qim_engine.rs:360–362 rejects routing.is_some() with clock_events. At1643–1644, refresh is tied to outer report ticks; accepting the parser combination alone would not implement the declared physical refresh law. R04's strict physical boundary, tie phase, observer ordering and retained-state design addresses the necessary theory. This remains an implementation task, not a failed scientific effect. The current rate function also hard-codes alpha0.5/theta7200 and the old adaptive campaign bounds epoch count to12; the new native configuration and campaign consumer must implement the frozen values explicitly.

No new runtime/resource/environment failure was observed: no run was attempted. Existing7200s/8GiB/one-thread/two-child limits are stated and must remain measured on every attempt.

## Accepted scope judgments

No unsupported global urban stability theorem was found in R01/R02/R04 or the contract's explicit scope limits. R04's physical-history and prefix/settlement premises are correctly conditional; full implementation validity is not inferred from donor names. Global equilibrium is not an additional completion gate.

Synthetic target calibration is admissible under the original no-external-data-learning constitution. Analytical held-out bounds/formula agreement are model/implementation verification, not empirical or independent city predictive validation. A new endogenous growth target relation can satisfy the declared synthetic scope if its definition, fit, integerization and actual allocation checks are distinct.

The matched bottleneck versus bottleneck+crossing2, fixed-population4-arm design is an appropriate rate-channel witness, and separate three-city growth trajectories can cover coupled LUTI. This does not permit treating a latent-rate rise or an unused bypass as actual induced traffic.

## Minimal closure before new outcomes

Publish the revised contract with the six fixes above and exact input/state/observable mappings. Then implement the new native consumer and law, retaining all negatives and historical identities. Re-review only changed predicates/derivations; there is no reason to repeat source surveys or add recursive audit gates. This first review does not authorize a full-Q04 COMPLETE result.

## Revised pre-outcome contract review — final current disposition

**Current disposition: ACCEPT_PRE_OUTCOME_CONTRACT. Remaining must-fix mathematical, semantic or coverage findings: NONE within the explicitly declared synthetic-Q04 scope.** This supersedes the first-snapshot MUST_FIX disposition above; the original negative review is retained as the diagnosis record.

Re-read the entire revised271-line contract directly, SHA2564c8cec7cb1fc7b4c14f58e6a4b847a0b008590748bbf69faa1c927bc424b4066, at unchanged source HEADcf385d7dc0f1fe5ba48355e954c95de965902e50. No new physical outcomes were used by this reviewer.

All six original findings are closed at the contract-definition level:

- Growth now has an explicit own-prior WORK-cost sigmoid, synthetic1250/750 requests at declared laboratory costs, positive scale, bounded integer requests[500,1500], distinct continuous/requested/placed quantities, an explicit missing-observation rule and capacity/pending consumer fixtures. This is substantive synthetic growth-response calibration; no empirical fit is asserted.
- Inherited three-process5s replay,10/5/2.5 means/curves, case-specific horizons/bins, empty handling, full-day denominator and28800->86400 restart are specified.
- All four final witness arms receive the new-law numerical/restart protocol; initial and late-window effect inequalities are checked at5s/2.5s on identical saved inputs. The contract correctly limits this to the saved5s slow history, rather than claiming a second independently evolved fine-grid trajectory or continuum certification.
- Y is now the source-plus-node waiting ledger sum; free travel is explicitly excluded, and hold is separate. The initial review's semantic mismatch is removed.
- Phi targets and first-step rates are distinguished, laboratory costs remain nonnegative, baseline identity is specified, and n=0 plus12 updates is explicit.
- The long campaign requires26 effective service observations or FAIL of its stated premise, recording the mask, count and retained coefficient product. The scope continues to exclude a closed-loop/global stability theorem.

The dimensioned rate/time/growth tolerances also remove the earlier ambiguous universal absolute tolerance. Full hashes of new baseline outputs necessarily become available after those baseline runs; the predeclared procedure chooses the baseline, not a later outcome-dependent recentering.

**Implementation status remains NOT_IMPLEMENTED/NOT_RUN for this completion campaign.** The source parser and old campaign/rate functions still need the authorized C-stage changes. Those known implementation tasks do not invalidate a frozen theory contract, and this audit does not call them PASS. A future failure of the frozen effect signs, calibration/closure predicates, resource bounds or retained-state comparisons must remain failure/blocked, not be repaired by lowering the contract.

This review did not find unsupported global-stability claims, an external-learning requirement, or a need to merge the separate housing and incremental economic land controllers into an invented total-floor model. The contract is a meaningful finite synthetic-Q04 completion operationalization under its explicit scope; whole-Q04 completion itself remains contingent on the complete new native evidence and final independent consumer audit.
