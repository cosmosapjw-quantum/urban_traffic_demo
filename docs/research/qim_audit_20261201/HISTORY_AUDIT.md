# MetroFlow development history and goal-drift audit

Appendix A of `docs/research/QIM_STRUCTURAL_AUDIT_20261201.md`. Written by an independent history sub-agent (read-only git inspection of a public clone). Seven claims were spot-checked by the main audit against the repository (event_budget origin, ATTRIBUTION_KO numbers, point-queue projection, campaign matrix, V09 search, P01 approximation clause, T04 tolerance); all held except one line number, corrected here (`native_engine.py:18`, not `:47`).

Audit target: `/home/claude/repo` at `819225133e3e00d2127e1c356d7d7897d87542dd` (branch `research/akm4-foundation-execution-20261130`), all 172 remote branches and 41 PR heads. Read-only git inspection only; no builds or simulations were run.

Working-tree notice: during this audit the main audit agent switched the sandbox checkout to `research/qim-structural-audit-20261201` (same commit; reflog 2026-12-01 20:09) and was editing five `crates/metroflow-rust` files (the C1 trace). This history audit did not make those changes. All cited line numbers and LOC were re-checked against HEAD blobs.

Status tags: **[E]** established (read directly in source, artifact or commit); **[D]** derived (inferred from several sources or computed from cited numbers); **[U]** unresolved (could not be verified). Machine-readable companion: `history_evidence.json` (13 epochs, 23 blockers, 139 cycles, 18 contracts, frontier timeline, LOC split). Helper scripts: `/home/claude/work/history/scripts/`.

## 0. Repository shape

- 2,351 commits; 2,203 are reachable from HEAD and 148 exist only on other refs (unmerged Nov-17 and Nov-21..23 branches, plus backups) [E: `git rev-list --all --not HEAD`].
- `origin/main` (the default branch) has not moved since `01c80b43` (2026-08-24, PR #23). HEAD is 1,782 commits ahead of it, touching 8,881 files. All V1/V03/AKM work lives off-main [E].
- Commits by day: 1,829 commits between 2026-11-16 and 2026-12-01. Of the commits since 2026-11-17, 1,633 carry R/C/S/L stage labels [E: subject regex, script in `scripts/`].
- At HEAD: 199 artifact directories with 7,868 files (≈1.2 GB) including 193 `*DISPOSITION*`/`*RECEIPT*` files, and 476 markdown docs [E].

## 1. Epochs

The epochs below are bounded by date, branch family and declared goal.

| Epoch | Dates | Branch family | Stated goal |
|---|---|---|---|
| EP0 | 03-26..03-31 | initial import | spec-kit bootstrap |
| EP1 | 07-08..07-13 | main (pre-PR) | runtime spine and accelerators |
| EP2 | 08-07..08-25 | agent/scalable-map, feat/map, codex, audit | city generation at scale, CI |
| EP3 | 10-23..10-25 | research/* pure-Python lanes | physics re-foundation |
| EP4 | 10-25..10-29 | v1/* PR #25–#40 | 21-node V1 delivery DAG |
| EP5 | 11-16..11-17 | v1/v03-acceptance (PR #41) + 4 unmerged branches | run the original V03 locally; Rust engine |
| EP6 | 11-18..11-19 | kcmb-* | kinetic–conservative bridge |
| EP7 | 11-19..11-24 | v03-* (~30) | exact representation repair |
| EP8 | 11-26..11-28 | v03-* (~27) | structural reset, Rust-only migration |
| EP9–EP11 | 11-28..11-30 | akm-*, akm2-*, akm3-* | kinetic mesoscopy research programmes |
| EP12 | 11-30..12-01 | akm4 planning + execution | AKM4 cycles 01–09 and fixed-node E continuations |

**EP0, initial import (7 commits).**
- Problem: city-builder traffic AI locks into shortest paths, shows weak bypass effects, repeats bridge/IC bottlenecks and has no land-use feedback (`docs/PRD.md@04923645`) [E].
- Physics and algorithm: mesoscopic link stock with node constraint `y ≤ min(D_e, S_f, cap)`; point-queue/LTM baseline; fixed multirate fast/medium/slow ticks (`docs/TRAFFIC_DYNAMICS_DESIGN.md@04923645`; commits `f26a1a2e`, `e2b2f0f6`) [E].
- Acceptance was qualitative: bottleneck and bypass direction, weekday/weekend, replay, no same-tick feedback. The benchmark was a "city100k-like" network with 64 zones and 10k–30k peak active trips, measured but with no thresholds (`docs/VALIDATION_BENCHMARK_PLAN.md`) [E].
- Code today: it survives only inside `src/metroflow`, which is quarantined. `src/metroflow/__init__.py` raises ImportError unless `METROFLOW_ENABLE_PYTHON_ORACLE=1`. It is dead for production [E].

**EP1, runtime spine (133 commits).**
- Physics and algorithm: NumPy SimulationState; deterministic point-queue node allocation; linear queue delay `base·(1+q/cap)`; integer-token agents; ranked-K routing with path-size correction; optional Rust PyO3 and JAX kernels (`docs/audit/metroflow_external_audit_20260711/03_ARCHITECTURE_AND_ALGORITHMS.md@01c80b43`) [E].
- Acceptance: NumPy/Rust parity and replay fingerprints.
- First blocker (07-11 external audit, `e428de84`): the integrated runtime produced zero turn demand, outflow and movement from active routes. Accessibility and land use lived on a separate WorldState spine [E].
- Repairs: a 07-12 small-probe remediation. Rejected along the way: the NN cost-to-go surrogate (MAE ratio 1.0581, seed gate 0/3) and the 65,536-link GPU run, which broke the 1e-3 drift gate [E].
- Code today: the Rust kernels `agent/edge/flow/routing/reroute/common` (1,652 LOC) are still compiled into `crates/metroflow-rust`, but only PyO3 functions and unit tests use them. Their Python consumer is quarantined, so they are dead [E].

**EP2, map scale (291 commits).**
- An 18-PR DAG (PR65–PR82) stopped at PR67. Frozen-head CI exposed a deterministic geometry failure (`growth_fabric_v1/river_constrained/seed17`), and PR68–PR81 were never reached (`cbdb9ff2`) [E].
- Tooling drift: the same ruff configuration reported 0 findings locally and 529 in CI (`pyproject.toml` comment, `edacc244`) [E].
- A Rust default-engine plan was written (pr/24, `5f0a1cd7`) but never merged [E].
- The traffic law did not change. Today the Python city code is quarantined; Rust atlas ports (`atlas_*.rs`, about 4.6k LOC with preparation) feed the V03 manifests [E].

**EP3, pure-Python lanes (10-23..10-25).**
- Built: a finite-storage CTM (Godunov), active-matter stop/move cohorts with a collision-derived potential, axioms A1–A7, terrain atlas, and interval-FIFO "PacketNetwork" packets [E].
- The project's own literature table already flagged "perfect network-wide FIFO: high computational cost" as a literature-supported risk (`docs/research/PURE_PYTHON_CTM_TRAFFIC_DESIGN_20261023.md` §2) [E].
- PacketNetwork was nevertheless chosen as the single V1 transport lineage (`docs/v1/PLAN.json@5caffbcf`, selected_architecture) [E].

**EP4, V1 plan (10-25..10-29).**
- `5caffbcf` froze a 21-node plan for a pure-Python headless simulator. It introduced 24 h, 7,200 s wall, 8 GiB peak RSS, and 3 cities × 3 runs × 24 h. It explicitly excluded a "Rust-primary rewrite" [E].
- Physics and algorithm: PacketNetwork plus the T02 finite-response latent two-state closure, T03 lane groups and T04 interval transfer, on 10 s ticks with an intra-tick junction event clock [E].
- On 10-26 the dependency rule was relaxed so that VERIFIED_SCOPED prerequisites suffice, and full CI and integration were deferred (`c954d71c`, PLAN v1.1.0) [E]. Within two days 14 nodes reached VERIFIED_SCOPED, but only 5 of 21 were ever ACCEPTED (P00, M01, T01, I01, M02). V03 has been BLOCKED since v1.1.11 (10-27). The node status counts are identical across the 44 later revisions up to v1.1.55 (11-28) [E: status census over all PLAN revisions].
- An early warning of the later root blocker: a 2-vehicle fixture needed 290 records (`docs/v1/FOUNDATION_REPORT_KO.md:102`). P01 explicitly did not reduce this number (`docs/v1/p01/PROFILE_KO.md:20–24`), yet P01 was marked VERIFIED_SCOPED [E].
- First V03 blocker (10-27, `7de7d0fd`, `caa276b7`):
  - river and valley inputs were PHYSICAL_INFEASIBLE because job support was short;
  - coastal exceeded `max_cohorts=20000`;
  - a hard-coded C02 adapter blocked the service model;
  - full calendars of 5,093,765 / 2,449,750 / 918,450 legs exceeded the self-imposed 20,000-leg budget [E].
- Repairs: factorized demand with an `unassigned_home` policy, release runtime and driver, and shared departure profiles (`b41f807c`) [E].
- Code today: all of `src/metroflow/v1` is quarantined. The Python V03 runner has been fenced since `97a933cf` (11-26) [E].

**EP5, local V03 and the Rust whole engine (11-16..11-17).**
- Local measurement on a Ryzen 5900X with 31.25 GiB showed that holding the full river calendar costs 1.42 GiB RSS. The 20k-leg cap was therefore not a physical limit (`docs/v1/V03_LOCAL_SCALING_KO.md`) [E].
- The user approved a Rust CPU core (AGENTS.md, 2026-11-16). The `NativeWholeEngine` (`92d13be4`) introduced three things:
  - `byte_budget=min(6 GiB, RSS)` and `RLIMIT_AS=8 GiB` (`tools/run_v1_local_acceptance.py:245,313-320`);
  - `event_budget=20000` (`src/metroflow/v1/native_engine.py:18`);
  - shortly after, the row quota `record_budget = bytes / size_of::<Part>()` (`1d3de56b`; `v1_road.rs:3907-3916`) [E].
- First full-city runs ended BLOCKED_RESOURCE at River 25,210 s, Coastal 32,650 s and Valley 25,600 s, with RSS of only 2.0–2.4 GB (`artifacts/v1_rust_completion_20261116/final_campaign/*.json`) [E].
- Separately, binary64 time resolution failed at 25,490 s (`cursor+h==cursor`, `event_probe.json`) and was fixed with a compensated event clock [E].
- Accounting fixes moved the frontier: v2 reached 25,350 / 32,660 / 25,600, and v3 reached 25,420 / 32,730 / 25,650 (`artifacts/v1_v03_workspace_20261117/gate_final_*.json`) [E].
- Decisive diagnosis (11-17, `ATTRIBUTION_KO.md`):
  - Partial head service duplicates every row into a new interval packet. Over 50 s it added +7.21M rows, interval splits +2.07M, and combine removed −0.59M.
  - Packets doubled every 50 s (×2–2.6), and wall time per 50 s chunk rose from 5.1 s to 91.3 s.
  - Bit-identical merges could remove 1.9% of rows; exact proportional merges cut packets by only 1.01–1.08×.
  - The report concluded that 24 h was "not achievable" without approximation (option A), a model change (B) or a scope change (C), all handed to the user (`AUDIT_BRIEF_KO.md` §6) [E].
- A Track A approximation (entry projection with h=1 s plus mark blocks) reached 26,080 s on the same evening but stayed on unmerged branches (`733843d3`) [E].

**EP6, KCMB (11-18..11-19).** Theory of a kinetic–conservative multiscale bridge, Chicago observation scoring, turn pockets and adaptive FIFO. V03 work in this epoch was 3-city preparation (8,461,965 legs) and a replay to 25,300 s; the frontier did not move (`docs/research/KCMB_NOFIT_V03_CODING_C6_C10_20261119_KO.md`) [E]. Today `v1_kcmb*.rs` (544 LOC) is unreachable from the native V03 entry point [D: static closure].

**EP7, v03 exact-representation loops (11-19..11-24, about 30 branches, 10 unmerged).**
- Techniques: lineage, event pages, keysets, Arc sharing, compact wire, FIFO moment, quantile and weighted-FIFO theorems [E].
- The Valley frontier moved 25,650 → 25,700 (`artifacts/v03_packet_lifetime_20261121/C10_ORIGINAL_100K_10S_25700.json`, 29,808,444 decoded rows) → 25,710 (`artifacts/v03_coding_reconstruction_20261123/C7_original_continuation.json`) → 25,720 [E].
- On 11-23 the user approved controlled model variants as separate versions, with V03 thresholds unchanged (AGENTS.md "2026-11-23 사용자 승인") [E].

**EP8, structural reset and Rust-only (11-26..11-28).**
- The plateau was quantified: tick cost rose from 3.565 s to 30.927 s per 10 s tick, a doubling time of 44.45 simulated seconds (R² 0.9977). By the project's own estimate, a ¼ byte reduction buys about 19 s (`docs/research/V03_STRUCTURAL_RESET_20261126.md` R03) [E].
- A point-queue projection of routed cars on the original Valley calendar finished all 86,400 s in 127.5 s with 0.52 GiB (`V03_VALLEY_POINT_QUEUE_20261126.md`) [E].
- Research identities ran further than the original:
  - entry quotient: 29,940 s;
  - delay/adaptive calendar: 32,820 s;
  - adaptive-rank identity: 25,760 s, then blocked toward 25,780 by `event_budget=20000` (`V03_ADAPTIVE_RANK_20261128.md` S09) [E].
- The original run: 25,730 was computed twice but its independent reload failed a journey guard (`e29e2ca5`). 25,750 was executed and recovered (`artifacts/v03_delay_state_20261127/S02_original25750.json`) [E].

**EP9–EP11, AKM / AKM2 / AKM3 (11-28..11-30).**
- AKM (D-series) states that it "replaces the research policy that subordinated implementation to V03 blockers" (`docs/akm/RESEARCH_SSOT_KO.md` header) [E]. Results:
  - D05: two moment-cone stops at 28,217.5 s;
  - D09: the city pilot stopped at 25,430/25,470 s on a 1M-row cap and later reached 26,310 s;
  - D11: NO_CANDIDATE [E].
- AKM2 (G-series) ended in a scoped terminal synthesis [E].
- AKM3 (K-series):
  - K12/K13 ran three full days with a different weighted-rank law: Valley 29.6 s / 0.33 GiB, River 155.0 s, Coastal 73.6 s. These completed 59.73% of source person-legs (`docs/akm3/RESEARCH_SSOT_KO.md` K12–K15) [E].
  - K14 re-ran the original 25,750→25,760 and was rejected: 95,601,045 logical rows against a limit of 94,448,066, with RSS 4.0 GB and zero byte-trace exceedance (`artifacts/akm3_k14_product_contract_20261130/C10_DISPOSITION.json`) [E].
- Rust backend recovery made Python frontend-only (`docs/research/RUST_BACKEND_RECOVERY_20261130_KO.md`) [E].

**EP12, AKM4 (11-30..12-01; 593 own commits on one branch).**
- 9 R1–R10/C1–C10 cycles plus 22 "fixed-node" E-continuations (`docs/akm4/RESEARCH_SSOT_KO.md`) [E].
- E8 on the original run:
  - packed 28 B Access rows cut journey bytes from 418,410,584 to 377,103,336. That raised the road allowance, so the row quota rose from 94,448,066 to 96,770,122, and 25,760 was accepted;
  - the next tick (25,770) then failed input validation: 95,601,045 stored rows against a new limit of 93,789,212;
  - a sealed dictionary removed that limit, after which Junction 5 hit the 20,000-iteration cap. It had done 19,996 head retirements and 10,158 partial serves (`artifacts/akm4_e8_{exact_stage_loop,dictionary,junction,coupled_rank}_20261201/DISPOSITION.json`) [E].
- Code today: headless AKM4 (≈12.2k LOC) is research-only. E8 environment flags (`METROFLOW_NATIVE_E8_*`) are compiled into the production `v1_road.rs` [E].

### Code reachability at 81922513 [D]

A static module closure from `v1_engine` (including `#[path]` submodules) gives the production V03 kernel:

| Area | LOC |
|---|---|
| V03 native engine core (`v1_engine/road/journey/calendar/routing/stage/history` + `ref_blocks/event_blocks/moment_dict/timed_incoming`, incl. tests and `lib.rs`) | ≈23.1k |
| Opt-in research compiled into the road kernel (`v1_rank_projection`, `v1_ready_rank`, `v1_e8_prefix`, `v1_e8_resident`) | 1.2k |
| Test-only V03 research | 1.9k |
| AKM modules inside `metroflow-rust` | 6.6k |
| `crates/metroflow-headless` (research-only) | 48.6k |
| Python `src/metroflow` (quarantined) | 96.9k |

Further reachability facts:
- The default Cargo feature of `metroflow-rust` is `akm-research`, which links the research crate into the production crate [E: `crates/metroflow-rust/Cargo.toml`].
- The `metroflow` control binary registers 78 subcommands. About 68 are research-stage backends; production V03 needs only `run`, `campaign` and the preparation commands [E: `crates/metroflow-control/src/main.rs`].
- The crates contain 43 distinct `METROFLOW_*` environment flags [E].
- The "original exact" run is executed with 22 environment settings, including three `METROFLOW_EXPERIMENTAL_*` flags. It resumes from checkpoints kept outside git under `$HOME/research_backups` (`artifacts/akm4_existing_e8_20261130/ORIGINAL_ENV.sh`, `artifacts/akm4_e8_coupled_rank_20261201/RUN_ORIGINAL.sh`) [E].
- A fresh 0→25,760 reproduction under that final flag set was not found [U].

## 2. "V09"

No artifact labelled V09 exists.

What was searched:
- all commit messages and bodies, for `V09|v09|V0.9|v0.9|V-09|version 0.9|V9`;
- every diff on every ref, with a `-G` regex. This returned 45 commits, and every hit is a Cargo crate version (`crossbeam-epoch v0.9.20`, `memoffset v0.9.1`, `version_check v0.9.5`, `miniz_oxide v0.9.1`), an OSM tag `route_ref="V9"`, or a mark group `car-v9`;
- 215 ref names, including PR heads;
- every committed file path;
- merge-commit PR titles #1–#26;
- tags (there are none);
- docs at HEAD for `v0.x` labels (only `AXIOMATIC_FOUNDATIONS` v0.1) [E].

PR titles and bodies of the unmerged PRs #27–#41 were not available offline; only their head commits were searched [U].

The nearest labels are:
- `docs/akm4/ACTIVE_CYCLE` = `09`, i.e. AKM4 cycle 09 "exact remerge and rejected frontier" (2026-11-30);
- AKM D09 (city pilot);
- AKM2 G09 (P1 activity integration);
- AKM3 K09 (connected scale);
- S09/C09/R09 stage labels (134 hits).

V09 should not be treated as V03 or as any of these without the user's confirmation.

## 3. Blocker families and causal lineage

Family letters follow the brief: (a) missing physics/closure, (b) mathematical inconsistency, (c) numerical, (d) state proliferation, (e) data structures/memory, (f) scheduler/event complexity, (g) checkpoint/recovery, (h) coupling, (i) policy/implementation mismatch, (j) environment.

| ID | Family | First seen | Recurrences / other names | Status |
|---|---|---|---|---|
| B01 turn demand zero; LUTI on separate spine | h | 07-11 `e428de84` | C02 hard-coded adapter (10-27); AKM4 B4 LUTI not in full-day city | LUTI absent from original V03 [E] |
| B02 CI geometry nondeterminism, tool drift | j | 08-08 `edacc244` | PR67 (08-10) | resolved [E] |
| B03 job-support infeasibility | h | 10-27 `7de7d0fd` | — | policy `unassigned_home` [E] |
| B04 20k cohort/leg/record budgets | i | 10-27 | journey record budget at 25,210 s (11-16) | superseded [E] |
| B05 no multi-block service adapter | h | 10-27 | — | resolved with synthetic 24-run registry [E] |
| B06 preparation O(L²), duplicated profiles | e | 10-29 `b41f807c` | 11-16 `58debca4` | resolved [E] |
| B07 binary64 `cursor+h==cursor` | c | 11-16 (25,490 s) | 39 sub-ULP events at Junction 5 (12-01) | mitigated [E] |
| B08 owner quotas, lifetime over-charge | i | 11-16 | v2/v3 accounting, Arc (B10) | resolved, exposed B09 [E] |
| **B09 interval-FIFO row/packet/event proliferation** | d | 11-17 `ATTRIBUTION_KO.md` (warnings 10-23, 10-25) | see the list below | **unresolved** [E] |
| B10 Arc/shared-payload double charge | e | 11-20 `4464a263` | 11-27 entry quotient S03; `ARC_PAIR_BUDGET` flag | flag-mitigated [E] |
| B11 checkpoint capture/validation/reload | g | 11-16 (River 25,350 checkpointability) | 25,730 reload failure (11-27); 300 s write timeout (11-27); capture 6.62 GB > 6 GiB (12-01) | mitigated [E] |
| **B12 junction loop cap 20,000** | f + i | 11-28 (adaptive) | 12-01 exact 25,770 | **current blocker** [E] |
| B13 journey Access rows set the road quota | e | 11-23 (AGENTS.md) | 12-01 packed/dictionary | repaired by moving the quota [E] |
| B14 row quota counts 48 B decoded Parts; stored rows are ≈13 B | i | 11-17 `1d3de56b` | K14 rejection at RSS 4.0 GB | policy-unresolved [D] |
| B15 AS 8 GiB hard limit against an RSS criterion; 6 GiB accounting | i | 11-16 `92d13be4` | Valley allocation failure at RSS 6.20 GiB | binding [E] |
| B16 wall time per tick grows | i/d | 11-17 | R03 doubling 44.45 s; 154 s per 10 s tick | unresolved [E] |
| B17 bus/noncar support gap | h | 11-28 D09 | K15, E2 | unresolved [E] |
| B18 kinetic closure gaps | a | 11-16 birth-moment counterexample | 11-18, 11-20/21, D05, K02/K03, E1 | unresolved [E] |
| B19 closure discontinuity (`U=min_c U_c`, Jensen bias 18.82×) | b | 11-18 | D13 velocity witness | documented [E] |
| B20 LUTI/routing not at city scale | h | 11-29 K08 | E3/E4 | unresolved [E] |
| B21 harness/environment | j | 11-17 | identity int/float (11-19); 23 worktrees removed (11-23); `NOT_RUN_NO_TOOL`; runner fenced (11-26) | partial [E] |
| B22 progress metric "19/21" vs 5/21 accepted | i | 10-26 `c954d71c` | P01 item; AKM4 "fulfilled" counters | persisting [E] |
| B23 "original identity" coupling | i | 11-17 | 11-23, K14, E8 | persisting [D] |

**B09 appeared under these names over time** [E]:
- "entry interval split" and "packet interval packing" (11-16);
- "transfer candidates" and "state validation workspace" (11-17);
- packing and transfer guards at 25,700 and 25,710 (11-20/21);
- "continuous keyset allocation" and "tick preflight" (11-27);
- "packet state budget" and "logical record limit" (11-28, K14, E8);
- "initial road input validation" (12-01).

**B12 has two independent causes** [E]:
- the cap was introduced 11-16 as a driver default and is not in `PLAN.json` or `release_matrix.json`;
- the multiplicity is genuine (19,996 retirements), not an infinite loop.

**Causal lineage (text graph).**
```
V1 choice: exact interval-FIFO PacketNetwork, binary64 identity, "no binning/no relaxation" (10-25..11-16)
  + morning demand ramp (Valley ≈25,200 s; only 1,338 veh-eq active at 25,750 s)
  └─▶ B09 partial-head-service duplication → rows ×2–2.6 / 50 s (79.8M rows ≈ 6.0×10^4 per active veh-eq)
        ├─▶ B08 owner/shared/lifetime guards (11-16/17)  [names: entry split, packing, transfer, checkpointability]
        ├─▶ B10 Arc double charge (11-20..27) ─┐
        ├─▶ B11 checkpoint capture/reload (11-16..12-01)
        ├─▶ B14 row quota = allowance/48 B ◀── B13 journey Access bytes shrink allowance
        │        (12-01: shrinking Access raised the quota → +10 s, rows unchanged at 95,601,045)
        ├─▶ B12 junction head-event multiplicity > 20,000 cap ◀── B07 sub-ULP event clock
        └─▶ B16 per-tick wall doubling (44 s) → 7,200 s budget infeasible by ≈185× at frontier
Independent: B17 service support (≥39.9% Valley person-trips unsupported), B18/B19 closure, B20 LUTI, B21 env, B22/B23 policy
```

**The 25,750–25,770 sequence** [E]:
1. 11-28: 25,760 rejected at 95,601,045 rows against a limit of 94,438,421.
2. 11-30, K14: same rejection, limit 94,448,066, excess 1,152,979. Peak RSS was 4,017,897,472 B and no byte trace exceeded its limit.
3. 11-30, E8 ordered prefix: only 156 exactly proportional eligible pairs and 2,637 removable rows, against 1,152,979 excess rows.
4. 12-01, E8 resident (approximate identity): blocked first by a capture limit, then reached 25,800, not promoted.
5. 12-01, packed Access: 25,760 accepted. Wall 190.97 s, advance 154.04 s, RSS 4,038,774,784 B, checkpoint 2,595,185,713 B. Checkpoint capture needed 6,253,824,067 of 6,442,450,944 B (97% of the limit). On the next attempt the journey owner stayed within its limit (1,287,373,584 of 5,789,255,799 B).
6. 25,770 input validation fails: 95,601,045 rows against 93,789,212.
7. Sealed dictionary: journey bytes 425,041,840 → 280,813,880; the logical quota rises to 102,514,821; the junction cap is hit at Junction 5.
8. Junction multiplicity census, then the coupled-rank rate memo: same block both times.

**Ratio of decoded rows to vehicles** [D]. At 25,750 s the native ledger shows 1,337.7 active vehicle-equivalents and 34,661,395 events, with `unsupported_legs` 610,820 of 918,450 (`artifacts/v03_adaptive_rank_20261128/S06_repack25750.json`), against 79,793,302 decoded road rows. That is about 60,000 rows per active vehicle-equivalent. In the D09 identity at 25,430 s, 18.19% of rows carried ≤1e-9 veh each, 1.42e-5 veh in total (`docs/akm/RESEARCH_SSOT_KO.md` §6.6) [E].

**Wall-time gap** [D]. A 24 h run inside 7,200 s requires about 0.083 s of wall per simulated second. At the frontier the run takes 15.4 s per simulated second, about 185× too slow, and that rate was doubling roughly every 44 simulated seconds. Before the morning peak, Valley ran 0→25,600 s in 131.9 s.

**Earlier V03 failures.** The calendar-memory, constructor, joint-check, service-access and route-latency documents (10-27..11-16) all fixed preparation costs on fixtures, with speedups such as 4.675 s → 0.013 s. Their own text states that they do not address the 20k-leg cap or the 24 h run [E: `docs/v1/V03_*_KO.md`].

**Original matrix ledger** [E]. Only `run1` of each case was ever executed, in the 11-16 campaigns. `run2_resume`, `run3` and the refined runs are `NOT_RUN_DEPENDENCY_BLOCKED` (`runtime_budget_campaign/CAMPAIGN.json`). "0/9" therefore means 3 failed and 6 never run, and the 8 h refinements (0/3) were never attempted. River (25,420 s) and Coastal (32,730 s) have no later forward run in HEAD artifacts; the latest is a 20 s prefix in K14 [E; unmerged branches only partially scanned, U].

## 4. Meta-audit of the research loop

**Loop count** [E/D]. About 139 loop units after 11-16:

| Family | Units |
|---|---|
| v03-* branches | 57 (+1 acceptance branch) |
| KCMB | 8 |
| AKM D | 10 |
| AKM2 | 9 |
| AKM3 | 16 |
| AKM4 | 9 cycles + 22 fixed-node continuations |
| Other engineering/diag | 6 |

Loop rituals are partly paperwork [E]:
- In AKM4 E8 "coupled rank", R1–R10 were committed between 19:02:07 and 19:02:31 on 12-01. Each R-file is two lines, pushed by `publish.sh`.
- Cycle 09's whole R1→C10 loop spans 18:48:33–19:03:38.

**Original-frontier movement per epoch (Valley, exact law, unchanged caps)** [E for endpoints, D for attribution]:

| Period | Frontier | Commits | Movement |
|---|---|---|---|
| Direct engineering 11-16..17 | 25,210/25,600 → 25,650 | ≈39 | +50 s (Valley, from 25,600), with River +210 s and Coastal +80 s from their first runs |
| KCMB | — | — | 0 |
| v03 loops 11-19..28 | 25,650 → 25,750 | ≈600–700 (date-range count; includes some KCMB and AKM-D commits) | +100 s |
| AKM / AKM2 | — | — | 0 (did not target V03) |
| AKM3 | — | — | 0 (K14 rejected) |
| AKM4 | 25,750 → 25,760 | 593 | +10 s |

Since the decisive diagnosis (11-17), about 1,790 commits produced +110 simulated seconds, roughly 0.06 s per commit.

**The same blocker was re-studied under new names** [E]:
- **Exact merges are insufficient.** 11-17 measured 1.9% / 1.01–1.08×. Later: cycle 08 found zero intra-packet duplicates, E8 ordered prefix found 2,637 removable rows, and cycle 09 reported "no legal row reduction".
- **Constant-factor byte savings buy seconds.** The 11-17 attribution said "minutes", and the 11-26 R03 estimate was "¼ → 19 s". On 12-01 packed and dictionary Access gave +10 s.
- **FIFO moment non-closure.** 11-16 counterexample; 11-20/21 no-go and nonclosure theorems; G04 nonidentifiability; D13; E8 "moment obstruction".
- **Guard-name churn.** B09's names are listed in §3.

The project's own anti-drift rule ALM2 (`docs/akm/RESEARCH_SSOT_KO.md` §6) says that two differentiated failed attempts on the same blocker should STOP that approach, and that "renaming a new blocker" does not reset the count. AKM4 nonetheless made six E8 continuations targeting 25,750–25,770 within about 20 hours, interleaved with E1 work [D]. AKM4's own plan forbids only repeating "the same failure with the same code" (`docs/akm4/RESEARCH_PLAN_KO.md` §10) [E]. The 11-28 PLAN `policy_changes` entry itself records that "repeated exact representation blocker loops do not constitute scientific progress" [E].

**Self-confirming verification.** Many checks labelled independent confirm determinism or reuse the same assumptions; they do not test physics against an independent reference [E]:

| Check | What it actually verifies |
|---|---|
| `artifacts/akm3_k10_matched_economy_20261129/C09_independent.py:27,45-50` | re-executes `target/release/metroflow native k09/k08/k07` and asserts byte equality with stored outputs |
| K05 checker (`.../C09_independent.py:120`) | calls `native k05 resume` |
| K09 checker (`:211`) | imports the K07 checker |
| "Byte-identical replay / fresh recovery" | determinism and codec round-trip, not physics |
| E1 references | RK4 or finer grids of the same law; the d256 frozen reference itself only reaches CDF 2/6 |
| Adaptive vs fixed comparisons | both are approximations; no exact reference |
| Independent review | native subagent `NOT_RUN_NO_TOOL` (PLAN `current_execution`; AKM SSOTs mention its absence 13×) |

On the positive side, most C09 checkers are stdlib-only re-implementations that use `Fraction` [E].

**Toy-to-city generalisation** [E/D]:
- "19/21 (90.5%)" was reported from VERIFIED_SCOPED fixtures (2-zone C02, 2-vehicle foundation) while 5/21 were accepted.
- AKM4 E3/E5/E6 are reported as "fulfilled" on a 36-directed-link authored graph with 100k residents (`artifacts/akm4_existing_e5_20261130/C10_DISPOSITION.json`).
- K08 LUTI ran on a 7/9-link lab with 6→10 people.
- The documents carry scope caveats, but the completion counters ("outstanding 3, actionable 2") aggregate these as fulfilled.

**Observers and audits improved while the failure stayed.** AKM4 "native computation economy" and the K04/K05/K06/E6/E7 audit ports gave large audit speedups (E7 21.68 s → 2.32 s; K04 1,707 ms → 13.9 ms). In the same period the original was "E8 … not retried". Streaming observer, observable buckets, receipt closure and zero-heap benchmarks (11-27/28) all landed while the frontier sat at 25,720–25,750 [E].

**Advanced mathematics never called by the runtime** [E]:
- the conditional event-count bound 2H+2J+1 is not used for the 20,000 cap;
- the rate-latency storage bound and the adaptive W1 partition live only in an opt-in identity;
- the coupled-rank macro integration (allocator 95,751→18) exists only in the `e8-stage-audit` binary, while production got a census-only `E8RateMemo` (`v1_road.rs:2106`);
- the FIFO quantile, weighted-FIFO and semigroup theorems, the KCMB envelope, and the E1 affine Taylor flow and balanced quotient live in research binaries, tests or quarantined Python.

**Hard gate over physical goal** [D]:
1. Bounded-error and alternative laws reached 26,080 / 29,940 / 32,820 / 86,400 s, including a point-queue run (the original design's baseline law) that projected routed cars only and finished the day in 127.5 s. All remained "distinct identity, not promoted".
   - None of the 17 `policy_changes` entries in PLAN v1.1.55 proposes a tolerance-based V03 law [E].
   - Yet V1's own P01 invariant (`PLAN.json@5caffbcf`) allows approximation when it is declared within an error budget ("근사는오차예산내명시") [E].
   - The V03 numerical criteria are tolerance-based (T04 `max(1 s, 2%)`), not bit-exact [E].
2. The implementation guards (20,000 iterations; 48 B per decoded row; AS = 8 GiB) were treated as immutable "original caps", although they block at RSS 2.9–4.0 GB.
3. The full 3×3 matrix and the refinements have not been re-run since 11-16.

**Created vs consumed** [D]:
- About 120 research branches; 148 commits orphaned on unmerged branches; 43 environment flags; 7,868 artifact files.
- Production V03 consumes about 24–27k LOC of Rust (static closure, including opt-in research submodules).
- Research-only code: 48.6k LOC headless + 6.6k AKM modules + 1.9k test-only + 3.2k bins. The quarantined Python (96.9k) is retained only as an oracle.

**What worked and should be preserved** [E]:
- Exact rollback and recovery. Every failed tick restores byte-identical checkpoint, canonical digest and ledger, e.g. `ea388708…` at 25,760 s.
- Quantitative root-cause attribution on 11-17, which was correct and predictive.
- Pre-registration: `release_interval_v1` NOT_ADOPT (`23d51c38`) and frozen forward-onset predictions with a SHA reported before receipts were opened (`V03_VALLEY_FORWARD_20261126.md`).
- Immutable cycle ledgers and PLAN versions, with SHA-pinned evidence.
- Separate person/vehicle/cargo ledgers with no demand deletion.
- Honest 0/9 and 0/3 reporting and an explicit failure taxonomy.
- Independent stdlib Fraction oracles.
- Preserved negative results (NN surrogate, GPU drift, E8 cache 0.92–1.02×).
- The local measurement that debunked the 20k-leg cap.

## 5. Original intent vs current implementation

| Contract | Introduced (doc/commit) | Kind | Current status |
|---|---|---|---|
| ~100k residents | PRD `04923645` (03-26) | product | met in inputs; original 0/9 [E] |
| Persistent citizens | PRD `04923645` | product | reinterpreted: V1 cohort ledger (10-25); AKM weighted owner cohorts, 152,220 in K12, "not 100k tracked individuals" [E] |
| 24 h day | `docs/v1/PLAN.json@5caffbcf` (10-25) | product | original 0/9; research law 3 days [E] |
| Wall ≤ 7,200 s | PLAN G-SCALE (10-25); `release_matrix` (10-27) | numerical acceptance | original unmet (≈185× gap at frontier [D]); K12 29.6 s [E] |
| Peak RSS ≤ 8 GiB | PLAN G-SCALE | numerical acceptance | never exceeded in original runs; highest seen 6.20 GiB in a guard-bypass diagnostic [E] |
| AS = 8 GiB | runner `92d13be4` (11-16); PLAN v1.1.24 | implementation guard | binding; stricter than RSS [E] |
| Internal accounting 6 GiB | `92d13be4`; PLAN v1.1.22 | implementation guard | binding; sets the row quota [E] |
| Logical-row quota = bytes / `size_of::<Part>()` (48 B) | `1d3de56b` (11-17), `v1_road.rs:3914` | implementation guard | blocked 25,760 at RSS 4.0 GB [E] |
| Junction cap 20,000 | `92d13be4`, `native_engine.py:18`, `v1_road.rs:4955-4978` | implementation guard, absent from PLAN/matrix | current blocker [E] |
| 20k cohorts/legs/records | 10-25..27 | implementation guard | superseded [E] |
| Event materialization (events stored per tick; 42.8M at 25,760) | Rust engine 11-16 | implementation choice | dominant state term [E] |
| FIFO | V1 C_FLOW/T03 + PacketNetwork (10-25) | modelling choice that hardened into representation identity | root of B09; the original design asked for point-queue/LTM [E/D] |
| Multi-modal (car/bus/freight) | PLAN `vehicle_classes` (10-25) | product | bus 261/85,000, noncar 0/51,000 in research days; ≥39.9% Valley person-trips unsupported [E] |
| LUTI, lagged, no same-tick feedback | PRD + constitution VII (03-26) | product + causal | lab and toy-graph only [E] |
| Replay / checkpoint resume | constitution III (03-26), G-REPLAY | product | met [E] |
| 3×3 + 3 refinements | PLAN V03 (10-25), `release_matrix` (10-27) | numerical acceptance | 0/9 (3 executed), 0/3 never attempted [E] |
| Tolerances 1e-9; T04 `max(1 s, 2%)` | PLAN `numerical_policy` (10-25) | numerical acceptance | never evaluated at 100k [E] |
| Pure Python; Rust-primary excluded | PLAN `product.exclusions` (10-25) | architecture | reversed 11-16; Rust-only by 11-26..30 [E] |
| No binning or relaxation | Rust implementation contract (11-16) | policy | stricter than V1 P01, which allowed approximation declared within an error budget; relaxed 11-23 for separate identities only [E] |

**Net drift** [D]. The 03-26 product asked for an explainable, replayable city–traffic–LUTI coupling on a point-queue/LTM baseline with qualitative bottleneck and bypass criteria. Three things changed along the way:
- the 10-25 V1 plan added hard 24 h, 7,200 s and 8 GiB targets;
- 11-16/17 implementation guards (6 GiB accounting, AS 8 GiB, 20,000 iterations, 48 B rows) were then elevated into "original caps";
- binary64 identity of an exact interval-FIFO representation became the de-facto acceptance criterion.

From 11-17 to 12-01, effort went mainly into preserving that identity. Physical delivery suffered: the LUTI loop, multimodal support and the bottleneck and bypass experiments on the 100k city remain unrun. Meanwhile the alternative laws that do run a full day, closer to the original LTM/point-queue intent, have not been put to the user as a PLAN revision.
