/- Formal core invariants for MetroFlow Q17 (v1.5.6):
   Scope notice: These theorems certify discrete Boolean, natural-number, and
   bitwise combinatorial cores only. Full DAG filesystem closure, IEEE-754
   rounding envelopes, tri-state NaN/CSV parsing, physical cycle absorption,
   engine contention scheduling, and city-scale proofs are implemented and
   verified separately in Rust (`C01`–`C10`, `V02`).
   1. R01: Hash-closure vs semantic-pass separation & structured verdict equality.
   2. R02: Counterfactual check order (`TRACE_EMPTY` precedes `BOUNDARY_UNRESOLVED`).
   3. R03: Per-cell balance sum, `post_exit` masking, replica bounds, empty-road cycle order.
   4. R04: Finite-phase trip timestamp ordering (`Nat`; tri-state `NaN`/negative handled in Rust).
   5. R05: Observation-anchor equality transitivity & dual-swap counterexample.
   6. R06: Non-empty parity observation count guard (`n = 0` rejected).
   7. R07: `P_H0` implies `P`, concrete `P ∧ ¬P_H0` witness (`H = 1 > 0`), `Nat` bound `B ≥ A`.
   8. R08: First-lawful-grant Boolean precondition (space, winner, before-commit, active window).
   9. R09: Hypergraph hitting-set duality, singleton deletion witness, `F={1,7}` non-monotone counterexample. -/
namespace MetroflowQimQ17

/-- R01: A leaf-failing mutation table violates approval closure even when byte hashes agree. -/
theorem r01_hash_closure_does_not_imply_semantic_pass (hashOk semOk : Bool)
    (h_bad : semOk = false) : (hashOk && semOk) = false := by
  simp [h_bad]

/-- R01: Structured rejection matches ONLY when code, stage, field, rc agree and sideEffect = 0. -/
structure RejectVerdict where
  code : Nat
  stage : Nat
  field : Nat
  rc : Nat
  sideEffect : Nat
deriving DecidableEq, Repr

theorem r01_reason_mismatch_rejected (exp obs : RejectVerdict)
    (h_diff : exp.code ≠ obs.code ∨ exp.stage ≠ obs.stage ∨ exp.field ≠ obs.field
              ∨ exp.rc ≠ obs.rc ∨ obs.sideEffect ≠ 0)
    (h_exp_clean : exp.sideEffect = 0) : exp ≠ obs := by
  intro h
  rcases h_diff with hc | hs | hf | hr | hse
  · exact hc (congrArg RejectVerdict.code h)
  · exact hs (congrArg RejectVerdict.stage h)
  · exact hf (congrArg RejectVerdict.field h)
  · exact hr (congrArg RejectVerdict.rc h)
  · rw [← h] at hse
    exact hse h_exp_clean

/-- R02: Check ordering invariant — empty trace (code 1) strictly precedes unresolved boundary (code 2). -/
def verifyTraceCode (emptyTrace : Bool) (ambigCount : Nat) : Nat :=
  if emptyTrace then 1 else if ambigCount > 0 then 2 else 0

theorem r02_empty_trace_precedes_ambiguous_boundary (ambig : Nat) :
    verifyTraceCode true ambig = 1 := by
  simp [verifyTraceCode]

/-- R02: Contradiction guard given implication `ph0 → y` (derived physically in Rust). -/
theorem r02_contradiction_rejected (y ph0 : Bool) (h_imp : ph0 = true → y = true) :
    ¬ (y = false ∧ ph0 = true) := by
  intro ⟨hy, hph⟩
  have := h_imp hph
  rw [hy] at this
  exact Bool.noConfusion this

/-- R03: Exact per-cell balance summed across all cells implies aggregate balance. -/
theorem r03_per_cell_conservation_sum : ∀ (xs : List (Nat × Nat × Nat)),
    (∀ t ∈ xs, t.1 = t.2.1 + t.2.2) →
    (xs.map (fun t => t.1)).sum = (xs.map (fun t => t.2.1)).sum + (xs.map (fun t => t.2.2)).sum
  | [], _ => by simp
  | (e, x, m) :: rest, h => by
    have hhead : e = x + m := h (e, x, m) (List.Mem.head rest)
    have htail := r03_per_cell_conservation_sum rest (fun t ht => h t (List.Mem.tail _ ht))
    simp only [List.map_cons, List.sum_cons]
    omega

/-- R03: Defining post_exit = exited - completed masks a completed decrement by 1 (D06_N06). -/
theorem r03_post_exit_residual_masks_decrement (offered exited completed onRoad pend : Nat)
    (h_comp : 1 ≤ completed) (h_le : completed ≤ exited)
    (h_bal : offered = exited + onRoad + pend) :
    offered = (completed - 1) + (exited - (completed - 1)) + onRoad + pend := by
  omega

/-- R03: Replica scale domain guard 1 ≤ r ≤ 64 excludes 0 and 65. -/
theorem r03_replica_bounds_exclude_0_and_65 (r : Nat) (hr : 1 ≤ r ∧ r ≤ 64) :
    r ≠ 0 ∧ r ≠ 65 := by
  omega

/-- R03: Empty-road cycle check (code 1) strictly precedes duplicate-vertex check (code 2). -/
def cycleRejectCode (emptyRoad hasDupVertex : Bool) : Nat :=
  if emptyRoad then 1 else if hasDupVertex then 2 else 0

theorem r03_empty_road_cycle_precedes_dup (hasDup : Bool) :
    cycleRejectCode true hasDup = 1 := by
  simp [cycleRejectCode]

/-- R04: Valid finite-phase timestamps satisfy `release ≤ offered ≤ entered ≤ exit ≤ complete`.
    Tri-state `NaN` legality and negative-entered rejection (`D05_N01`) are enforced in Rust. -/
theorem r04_trip_event_chain (rel off ent ex comp : Nat)
    (h1 : rel ≤ off) (h2 : off ≤ ent) (h3 : ent ≤ ex) (h4 : ex ≤ comp) :
    rel ≤ comp ∧ ent ≤ comp := by
  omega

/-- R05: External observation anchor defeats simultaneous raw & display hash substitution. -/
theorem r05_anchor_defeats_dual_swap (anchor rawHash dispHash : Nat)
    (h_anchor : rawHash = anchor) (h_disp : dispHash = rawHash) :
    dispHash = anchor := by
  rw [h_disp, h_anchor]

theorem r05_dual_swap_counterexample (anchor fake : Nat) (h_ne : fake ≠ anchor) :
    (fake = fake) ∧ (fake ≠ anchor) := by
  exact ⟨rfl, h_ne⟩

/-- R06: Non-empty parity observation count invariant: n = 0 cannot certify equality. -/
def parityCertified (n : Nat) (allEqual : Bool) : Bool :=
  (n > 0) && allEqual

theorem r06_empty_digests_cannot_certify_parity (eqFlag : Bool) :
    parityCertified 0 eqFlag = false := by
  simp [parityCertified]

/-- R07: Abstract `P_H0 = P ∧ (H = 0)` implies `P`; concrete witness satisfies `P ∧ ¬P_H0`. -/
theorem r07_ph0_implies_p (p : Prop) (h : Nat) (hp : p ∧ h = 0) : p :=
  hp.1

structure CycleState where
  pBoundHolds : Bool
  holesTotal : Nat
deriving DecidableEq, Repr

def pH0Holds (st : CycleState) : Bool :=
  st.pBoundHolds && (st.holesTotal == 0)

theorem r07_p_not_implies_ph0 :
    ∃ st : CycleState, st.pBoundHolds = true ∧ pH0Holds st = false :=
  ⟨⟨true, 1⟩, rfl, rfl⟩

/-- R07: Discrete `Nat` upper-space core (`B = S - O` bounds `A = S - O - R - H`).
    IEEE-754 `f64` tolerance envelopes (`ε_space`, `ε_num`) are checked in Rust. -/
theorem r07_storage_upper_bound (s o r h eps req : Nat)
    (hb : (s - o) + eps < req) :
    (s - o - r - h) + eps < req := by
  omega

/-- R08: Lawful hold requires sufficient space, winner status, before-commit, and active window. -/
def lawfulHold (spaceGeReq : Bool) (isWinner : Bool) (beforeCommit : Bool) (activeWindow : Bool) : Bool :=
  spaceGeReq && isWinner && beforeCommit && activeWindow

theorem r08_insufficient_space_never_held (w c a : Bool) :
    lawfulHold false w c a = false := by
  simp [lawfulHold]

theorem r08_loser_never_held (sp c a : Bool) :
    lawfulHold sp false c a = false := by
  simp [lawfulHold]

theorem r08_after_commit_never_held (sp w a : Bool) :
    lawfulHold sp w false a = false := by
  simp [lawfulHold]

theorem r08_expired_never_held (sp w c : Bool) :
    lawfulHold sp w c false = false := by
  simp [lawfulHold]

/-- R09: Full transversal duality: K hits every D ∈ F iff no D ∈ F is disjoint from K. -/
theorem r09_iff_hitting_set (F : List Nat) (K : Nat) :
    (∀ d ∈ F, (K &&& d) ≠ 0) ↔ ¬ (∃ d ∈ F, (K &&& d) = 0) := by
  constructor
  · intro hall ⟨d, hd, hz⟩
    exact hall d hd hz
  · intro hno d hd
    intro hz
    exact hno ⟨d, hd, hz⟩

/-- R09: Dropping singleton bit kBit from K with `K ∩ D = kBit` leaves witness `D` unhit. -/
theorem r09_deletion_witness_unhit (kBit kMask d : Nat)
    (h_inter : (kMask &&& d) = kBit) (h_bit : (kMask &&& kBit) = kBit) :
    ((kMask ^^^ kBit) &&& d) = 0 := by
  apply Nat.eq_of_testBit_eq
  intro i
  simp only [Nat.testBit_and, Nat.testBit_xor, Nat.zero_testBit]
  have hi_inter := congrArg (fun x => x.testBit i) h_inter
  have hi_bit := congrArg (fun x => x.testBit i) h_bit
  simp only [Nat.testBit_and] at hi_inter hi_bit
  cases hk : kMask.testBit i <;> cases hd : d.testBit i <;> cases hb : kBit.testBit i <;>
    simp_all

/-- R09: Valid non-monotone counterexample `F = {1, 7}` (3 bits, matching `minima.rs`):
    `1 ⊂ 7` (proper subset in `F`), yet ALL 1-bit deletions of `7` (`6, 5, 3`) lie outside `F`.
    Hence 1-bit deletion falsely classifies `7` as inclusion-minimal; full `h_F(D) = D` is required. -/
theorem r09_nonmonotone_one_bit_deletion_fails :
    let F : List Nat := [1, 7]
    (1 ∈ F ∧ 7 ∈ F ∧ (1 &&& 7) = 1 ∧ 1 ≠ 7) ∧
    ((7 ^^^ 1) ∉ F ∧ (7 ^^^ 2) ∉ F ∧ (7 ^^^ 4) ∉ F) := by
  decide

end MetroflowQimQ17
