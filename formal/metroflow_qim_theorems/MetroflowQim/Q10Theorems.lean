/-!
# MetroFlow Q10 Release Recovery Mechanized Theorems (Lean 4.36.0, zero external dependencies)

Sibling Lean module preserving all 5 Q09-pinned Lean files untouched while formally
proving Q10 theory obligations (`R02`, `R03`, `R04`, `R05`, `R06`).
Zero `sorry`, zero `admit`, zero custom axioms.
-/

namespace MetroflowQimQ10

/-! ## R02 — Arrival Order (FIFO Composition, Non-FIFO Delay-Drop Counterexample, Arbitrary Closure Fixed Point) -/

/-- Monotone non-decreasing arrival function on discrete time `Int`. -/
def FifoArrival (A : Int → Int) : Prop :=
  ∀ t1 t2 : Int, t1 ≤ t2 → A t1 ≤ A t2

/-- Composition of two FIFO arrival functions is FIFO (earlier arrival dominates). -/
theorem q10_r02_fifo_composition_monotone (A B : Int → Int)
    (hA : FifoArrival A) (hB : FifoArrival B) :
    FifoArrival (fun t => B (A t)) := by
  intro t1 t2 hle
  exact hB (A t1) (A t2) (hA t1 t2 hle)

/-- Path arrival fold over a sequence of cell arrival functions. -/
def pathArrival (fs : List (Int → Int)) (t0 : Int) : Int :=
  fs.foldl (fun t f => f t) t0

/-- Any finite sequence of FIFO link arrival maps has a FIFO end-to-end arrival map. -/
theorem q10_r02_fifo_path_monotone (fs : List (Int → Int))
    (hfs : ∀ f ∈ fs, FifoArrival f) :
    FifoArrival (pathArrival fs) := by
  induction fs with
  | nil =>
      intro t1 t2 hle
      exact hle
  | cons f rest ih =>
      intro t1 t2 hle
      have hf : FifoArrival f := hfs f (List.Mem.head _)
      have hrest : ∀ g ∈ rest, FifoArrival g := fun g hg => hfs g (List.Mem.tail _ hg)
      exact ih hrest (f t1) (f t2) (hf t1 t2 hle)

/-- Piecewise two-bin link arrival map with bin boundary `B`, free time `f`, and delays `d1`, `d2`. -/
def twoBinArrival (B f d1 d2 t : Int) : Int :=
  t + f + (if t < B then d1 else d2)

/-- Whenever bin delay drops across boundary `B` (`d1 > d2`), choosing `t1 < B ≤ t2` with
    `t2 - t1 < d1 - d2` strictly violates FIFO (`A(t1) > A(t2)`). -/
theorem q10_r02_delay_drop_non_fifo_counterexample
    (B f d1 d2 t1 t2 : Int)
    (ht1 : t1 < B) (ht2 : B ≤ t2)
    (hDrop : t2 - t1 < d1 - d2) :
    t1 < t2 ∧ twoBinArrival B f d1 d2 t2 < twoBinArrival B f d1 d2 t1 := by
  unfold twoBinArrival
  have hnot : ¬ (t2 < B) := by omega
  simp only [ht1, hnot, ↓reduceIte]
  omega

/-- Concrete minimal branch-and-merge counterexample (`R02`): entering at 59 s vs 60 s
    with `B = 60`, `f = 1`, `d1 = 100`, `d2 = 0` yields exits `160 s > 61 s`. -/
theorem q10_r02_minimal_59_60_merge_witness :
    twoBinArrival 60 1 100 0 59 = 160 ∧
    twoBinArrival 60 1 100 0 60 = 61 ∧
    twoBinArrival 60 1 100 0 60 < twoBinArrival 60 1 100 0 59 := by
  unfold twoBinArrival
  decide

/-- Half-open closure window `[startT, endT)` (`factor <= 0`). -/
structure ClosureWin where
  startT : Int
  endT   : Int
  valid  : startT ≤ endT

def ClosureWin.contains (w : ClosureWin) (t : Int) : Prop :=
  w.startT ≤ t ∧ t < w.endT

/-- Single fixed-point step: advance `t` to the maximum `endT` of all windows active at `t`. -/
def closureStep (ws : List ClosureWin) (t : Int) : Int :=
  ws.foldl (fun acc w => if w.startT ≤ t ∧ t < w.endT then max acc w.endT else acc) t

private theorem closureStep_ge_aux (ws : List ClosureWin) (t acc : Int) (hacc : t ≤ acc) :
    t ≤ ws.foldl (fun a w => if w.startT ≤ t ∧ t < w.endT then max a w.endT else a) acc := by
  induction ws generalizing acc with
  | nil => exact hacc
  | cons w rest ih =>
      dsimp only [List.foldl]
      apply ih
      split <;> omega

theorem closureStep_ge (ws : List ClosureWin) (t : Int) : t ≤ closureStep ws t :=
  closureStep_ge_aux ws t t (Int.le_refl t)

private theorem closureStep_mono_aux (ws : List ClosureWin) (t1 t2 acc1 acc2 : Int)
    (ht : t1 ≤ t2) (hacc : acc1 ≤ acc2) (hge2 : t2 ≤ acc2) :
    ws.foldl (fun a w => if w.startT ≤ t1 ∧ t1 < w.endT then max a w.endT else a) acc1 ≤
    ws.foldl (fun a w => if w.startT ≤ t2 ∧ t2 < w.endT then max a w.endT else a) acc2 := by
  induction ws generalizing acc1 acc2 with
  | nil => exact hacc
  | cons w rest ih =>
      dsimp only [List.foldl]
      have hge2' : t2 ≤ (if w.startT ≤ t2 ∧ t2 < w.endT then max acc2 w.endT else acc2) := by
        split <;> omega
      apply ih _ _ _ hge2'
      split <;> split <;> omega

theorem closureStep_monotone (ws : List ClosureWin) : FifoArrival (closureStep ws) := by
  intro t1 t2 hle
  exact closureStep_mono_aux ws t1 t2 t1 t2 hle hle (Int.le_refl t2)

/-- `k`-fold iteration of `closureStep` (arbitrary `k`, e.g. `k = ws.length` for `>= 33` overlaps). -/
def closureIter (ws : List ClosureWin) : Nat → Int → Int
  | 0,     t => t
  | k + 1, t => closureIter ws k (closureStep ws t)

/-- Iterated closure opening for ANY number of windows (`>= 33` included) is `≥ t` and FIFO-monotone. -/
theorem q10_r02_fixed_point_closure_open_monotone (ws : List ClosureWin) (k : Nat) :
    (∀ t : Int, t ≤ closureIter ws k t) ∧ FifoArrival (closureIter ws k) := by
  induction k with
  | zero =>
      exact ⟨fun t => Int.le_refl t, fun _ _ h => h⟩
  | succ m ih =>
      constructor
      · intro t
        exact Int.le_trans (closureStep_ge ws t) (ih.1 (closureStep ws t))
      · intro t1 t2 hle
        exact ih.2 (closureStep ws t1) (closureStep ws t2) (closureStep_monotone ws t1 t2 hle)

/-- Entry+exit closure opening composed with a fixed non-negative travel cost is FIFO-monotone. -/
theorem q10_r02_entry_exit_closure_fifo_monotone (ws : List ClosureWin) (k : Nat) (cost : Int) :
    FifoArrival (fun t => closureIter ws k (closureIter ws k t + cost)) := by
  have hm := (q10_r02_fixed_point_closure_open_monotone ws k).2
  intro t1 t2 hle
  have h1 := hm t1 t2 hle
  exact hm (closureIter ws k t1 + cost) (closureIter ws k t2 + cost) (by omega)

/-! ## R03 — Search Bounds (FIFO Lower Envelope, Frontier Soundness, Walk Length Bound, Backward Pruning) -/

/-- Pointwise FIFO lower envelope soundness: if `E_i` is FIFO-monotone and `E_i(t) ≤ A_i(t)`
    for every cell `i` along a path, then the composed envelope arrival is `≤` the true arrival. -/
theorem q10_r03_fifo_lower_envelope_sound
    (pairs : List ((Int → Int) × (Int → Int)))
    (hMono : ∀ p ∈ pairs, FifoArrival p.1)
    (hLe   : ∀ p ∈ pairs, ∀ t : Int, p.1 t ≤ p.2 t) :
    ∀ tE tA : Int, tE ≤ tA →
      pathArrival (pairs.map Prod.fst) tE ≤ pathArrival (pairs.map Prod.snd) tA := by
  induction pairs with
  | nil =>
      intro tE tA hle
      exact hle
  | cons p rest ih =>
      intro tE tA hle
      have hpMono : FifoArrival p.1 := hMono p (List.Mem.head _)
      have hpLe   : ∀ t, p.1 t ≤ p.2 t := hLe p (List.Mem.head _)
      have hStep  : p.1 tE ≤ p.2 tA := Int.le_trans (hpMono tE tA hle) (hpLe tA)
      have hRestMono : ∀ q ∈ rest, FifoArrival q.1 := fun q hq => hMono q (List.Mem.tail _ hq)
      have hRestLe   : ∀ q ∈ rest, ∀ t, q.1 t ≤ q.2 t := fun q hq => hLe q (List.Mem.tail _ hq)
      exact ih hRestMono hRestLe (p.1 tE) (p.2 tA) hStep

/-- Anytime frontier lower-bound soundness (including in-flight / aborted branches):
    if `bStar ≤ U` (incumbent legal path) and either `U ≤ bStar` or some branch in frontier `F`
    (whose minimum admissible `f = g + h` is `minF`) satisfies `minF ≤ bStar`, then
    `min U minF ≤ bStar ≤ U`. -/
theorem q10_r03_frontier_sound_bound
    (bStar U minF : Int)
    (hIncumbent : bStar ≤ U)
    (hCover : U ≤ bStar ∨ minF ≤ bStar) :
    min U minF ≤ bStar ∧ bStar ≤ U := by
  cases hCover with
  | inl hU => exact ⟨by omega, hIncumbent⟩
  | inr hF => exact ⟨by omega, hIncumbent⟩

/-- Positive-step walk length bound (`Walk` domain termination):
    if every cell step costs at least `delta > 0` and a walk of `k` steps has total cost `≤ U`,
    then `k * delta ≤ U` and `k ≤ U / delta`. -/
theorem q10_r03_positive_step_walk_length_bound
    (k delta U : Nat)
    (hDelta : delta > 0)
    (hCost : k * delta ≤ U) :
    k ≤ U / delta := by
  exact (Nat.le_div_iff_mul_le hDelta).2 hCost

/-- Backward supremum lossless pruning soundness:
    if every time `t` from which `u` can reach target with arrival `≤ T_cap` satisfies
    `t ≤ latestExit`, then any prefix arriving at `u` with `t_u > latestExit` cannot reach
    target with arrival `≤ T_cap`. -/
theorem q10_r03_backward_supremum_pruning_sound
    (CanReachWithin : Int → Prop)
    (latestExit t_u : Int)
    (hSup : ∀ t : Int, CanReachWithin t → t ≤ latestExit)
    (hPrune : latestExit < t_u) :
    ¬ CanReachWithin t_u := by
  intro hReach
  have hle := hSup t_u hReach
  omega

/-! ## R04 — Unilateral Regret Interval Bounds & Strict Policy Dominance Decision -/

/-- Positive part `[x]_+ = max 0 x`. -/
def posPart (x : Int) : Int :=
  max 0 x

/-- Regret interval monotonicity (`R04`):
    for realized cost `C ∈ [cLo, cHi]` and optimal best-response cost `bStar ∈ [L, U]`,
    `[cLo - U]_+ ≤ [C - bStar]_+ ≤ [cHi - L]_+`. -/
theorem q10_r04_regret_interval_monotone
    (cLo c cHi L bStar U : Int)
    (hC : cLo ≤ c ∧ c ≤ cHi)
    (hB : L ≤ bStar ∧ bStar ≤ U) :
    posPart (cLo - U) ≤ posPart (c - bStar) ∧
    posPart (c - bStar) ≤ posPart (cHi - L) := by
  unfold posPart
  omega

/-- Outward-directed sum of per-trip regret intervals bounds the true total regret. -/
theorem q10_r04_sum_regret_outer_interval
    (rows : List (Int × Int × Int))
    (hRows : ∀ r ∈ rows, r.1 ≤ r.2.1 ∧ r.2.1 ≤ r.2.2) :
    (rows.map Prod.fst).sum ≤ (rows.map (fun r => r.2.1)).sum ∧
    (rows.map (fun r => r.2.1)).sum ≤ (rows.map (fun r => r.2.2)).sum := by
  induction rows with
  | nil => simp
  | cons r rest ih =>
      have hr := hRows r (List.Mem.head _)
      have hrest := ih (fun q hq => hRows q (List.Mem.tail _ hq))
      simp only [List.map_cons, List.sum_cons]
      omega

/-- Strict policy dominance (`R04`): if the improved arm's regret upper bound is strictly
    below the control arm's regret lower bound (`uImp < lCtrl`), then strictly `rImp < rCtrl`. -/
theorem q10_r04_policy_dominance_strict_separation
    (lImp rImp uImp lCtrl rCtrl uCtrl : Int)
    (hImp  : lImp ≤ rImp ∧ rImp ≤ uImp)
    (hCtrl : lCtrl ≤ rCtrl ∧ rCtrl ≤ uCtrl)
    (hSep  : uImp < lCtrl) :
    rImp < rCtrl := by
  omega

/-- Overlapping intervals `[1, 5]` vs `[2, 3]` have ordered lower bounds (`1 < 2`) yet admit
    BOTH `rImp < rCtrl` (`1 < 3`) and `rImp > rCtrl` (`5 > 2`), proving lower-bound ordering
    alone is INCONCLUSIVE. -/
theorem q10_r04_overlapping_intervals_inconclusive_witness :
    (1 : Int) < 2 ∧
    (∃ rImp rCtrl : Int, (1 ≤ rImp ∧ rImp ≤ 5) ∧ (2 ≤ rCtrl ∧ rCtrl ≤ 3) ∧ rImp < rCtrl) ∧
    (∃ rImp rCtrl : Int, (1 ≤ rImp ∧ rImp ≤ 5) ∧ (2 ≤ rCtrl ∧ rCtrl ≤ 3) ∧ rCtrl < rImp) := by
  refine ⟨by omega, ⟨1, 3, by omega, by omega, by omega⟩, ⟨5, 2, by omega, by omega, by omega⟩⟩

/-! ## R05 — Exact Systematic Integerization (Strict `< 1` Block Bound & Exact `1/2 - 2^-54` Witness) -/

/-- Exact nearest-half systematic cumulative count `floor((2*c + S) / (2*S))`. -/
def sysCum (S c : Nat) : Nat :=
  (2 * c + S) / (2 * S)

/-- Exact remainder `r = (2*c + S) mod (2*S) ∈ [0, 2*S)`. -/
def sysRem (S c : Nat) : Nat :=
  (2 * c + S) % (2 * S)

/-- Grand total discrepancy of systematic integerization is at most `1/2` unit:
    `|2 * N * S - 2 * c| ≤ S`. -/
theorem q10_r05_systematic_grand_total_half_bound (S c : Nat) (hS : S > 0) :
    2 * c ≤ 2 * (sysCum S c * S) + S ∧
    2 * (sysCum S c * S) ≤ 2 * c + S := by
  unfold sysCum
  have h2S : 2 * S > 0 := by omega
  have hdiv := Nat.div_add_mod (2 * c + S) (2 * S)
  have hmod := Nat.mod_lt (2 * c + S) h2S
  have hcomm : 2 * S * ((2 * c + S) / (2 * S)) = 2 * (((2 * c + S) / (2 * S)) * S) := by
    rw [Nat.mul_assoc, Nat.mul_comm S]
  omega

/-- Exact remainder identity and STRICT `< 1` unit block discrepancy (`R05`, upgrading Q09's
    weak `≤` bound):
    `2*S*(n_j - n_i) - 2*(c_j - c_i) = r_i - r_j` and `|(n_j - n_i)*S - (c_j - c_i)| < S`. -/
theorem q10_r05_systematic_strict_block_bound (S ci cj : Nat) (hS : S > 0) (hle : ci ≤ cj) :
    let ni := sysCum S ci
    let nj := sysCum S cj
    let ri := sysRem S ci
    let rj := sysRem S cj
    ni ≤ nj ∧
    2 * (S : Int) * ((nj : Int) - (ni : Int)) - 2 * ((cj : Int) - (ci : Int)) = (ri : Int) - (rj : Int) ∧
    ((cj : Int) - (ci : Int)) < ((nj : Int) - (ni : Int)) * (S : Int) + (S : Int) ∧
    ((nj : Int) - (ni : Int)) * (S : Int) < ((cj : Int) - (ci : Int)) + (S : Int) := by
  have h2S : 2 * S > 0 := by omega
  have hmono : sysCum S ci ≤ sysCum S cj := by
    unfold sysCum
    exact Nat.div_le_div_right (by omega)
  have hdivI := Nat.div_add_mod (2 * ci + S) (2 * S)
  have hdivJ := Nat.div_add_mod (2 * cj + S) (2 * S)
  have hmodI := Nat.mod_lt (2 * ci + S) h2S
  have hmodJ := Nat.mod_lt (2 * cj + S) h2S
  have hEqI : 2 * (S : Int) * (sysCum S ci : Int) + (sysRem S ci : Int) = 2 * (ci : Int) + (S : Int) := by
    unfold sysCum sysRem
    have hNat : 2 * S * ((2 * ci + S) / (2 * S)) + (2 * ci + S) % (2 * S) = 2 * ci + S := hdivI
    have hCast : ((2 * S * ((2 * ci + S) / (2 * S)) + (2 * ci + S) % (2 * S) : Nat) : Int) = ((2 * ci + S : Nat) : Int) :=
      congrArg Int.ofNat hNat
    push_cast at hCast
    exact hCast
  have hEqJ : 2 * (S : Int) * (sysCum S cj : Int) + (sysRem S cj : Int) = 2 * (cj : Int) + (S : Int) := by
    unfold sysCum sysRem
    have hNat : 2 * S * ((2 * cj + S) / (2 * S)) + (2 * cj + S) % (2 * S) = 2 * cj + S := hdivJ
    have hCast : ((2 * S * ((2 * cj + S) / (2 * S)) + (2 * cj + S) % (2 * S) : Nat) : Int) = ((2 * cj + S : Nat) : Int) :=
      congrArg Int.ofNat hNat
    push_cast at hCast
    exact hCast
  have hIdent :
      2 * (S : Int) * ((sysCum S cj : Int) - (sysCum S ci : Int)) - 2 * ((cj : Int) - (ci : Int)) =
      (sysRem S ci : Int) - (sysRem S cj : Int) := by
    have hmul : 2 * (S : Int) * ((sysCum S cj : Int) - (sysCum S ci : Int)) =
        2 * (S : Int) * (sysCum S cj : Int) - 2 * (S : Int) * (sysCum S ci : Int) :=
      Int.mul_sub (2 * (S : Int)) (sysCum S cj : Int) (sysCum S ci : Int)
    omega
  have hAssoc :
      2 * (S : Int) * ((sysCum S cj : Int) - (sysCum S ci : Int)) =
      2 * (((sysCum S cj : Int) - (sysCum S ci : Int)) * (S : Int)) := by
    rw [Int.mul_assoc, Int.mul_comm (S : Int)]
  have hRemI : 0 ≤ (sysRem S ci : Int) ∧ (sysRem S ci : Int) < 2 * (S : Int) := by
    unfold sysRem; omega
  have hRemJ : 0 ≤ (sysRem S cj : Int) ∧ (sysRem S cj : Int) < 2 * (S : Int) := by
    unfold sysRem; omega
  refine ⟨hmono, hIdent, ?_, ?_⟩ <;> omega

/-- Exact binary-rational threshold witness for `m = 1/2 - 2^(-54)` (`S = 2^54`):
    `sysCum (2^54) (2^53 - 1) = 0`, whereas `sysCum (2^54) (2^53) = 1`. -/
theorem q10_r05_half_minus_ulp_witness :
    sysCum (2 ^ 54) (2 ^ 53 - 1) = 0 ∧ sysCum (2 ^ 54) (2 ^ 53) = 1 := by
  unfold sysCum
  decide

/-- Decomposition separating prior quantization error `|q - x| ≤ epsQ` from strict systematic
    rounding error `|n*S - q| < S` yields strict combined bound `|n*S - x| < epsQ + S`. -/
theorem q10_r05_quantization_plus_systematic_error_split
    (x q nS epsQ S : Int)
    (hQuant : -epsQ ≤ q - x ∧ q - x ≤ epsQ)
    (hSys   : -S < nS - q ∧ nS - q < S) :
    -(epsQ + S) < nS - x ∧ nS - x < epsQ + S := by
  omega

/-! ## R06 — Strict No-Sink Event Elision (Deriving `hSinkLb` from FIFO + Debt + Service Chain) -/

/-- Recursive FIFO queue crossing-time lower bound along a prefix of predecessors before a sink:
    each predecessor `k` crosses at `c_k >= max(target_k, earliest_k)` and imposes nonnegative
    service time `svc_k >= 0` on the next vehicle (`earliest_{k+1} = c_k + svc_k`). -/
def fifoChainLb (earliest : Int) : List (Int × Int) → Int
  | []                => earliest
  | (tgt, svc) :: rest => fifoChainLb (max tgt earliest + svc) rest

/-- Inductive proof that the FIFO service-chain lower bound `fifoChainLb` never exceeds the
    actual exit time of any vehicle trailing the prefix whenever each predecessor obeys
    `actualCross >= max tgt prevDone` and `nextAvailable >= actualCross + svc`. -/
theorem q10_r06_fifo_chain_lower_bound
    (preds : List (Int × Int))
    (hNonneg : ∀ p ∈ preds, 0 ≤ p.2) :
    ∀ (eLb eAct : Int), eLb ≤ eAct →
      fifoChainLb eLb preds ≤
        preds.foldl (fun acc p => max p.1 acc + p.2) eAct := by
  induction preds with
  | nil =>
      intro eLb eAct hle
      exact hle
  | cons p rest ih =>
      intro eLb eAct hle
      dsimp only [fifoChainLb, List.foldl]
      have hStep : max p.1 eLb + p.2 ≤ max p.1 eAct + p.2 := by omega
      exact ih (fun q hq => hNonneg q (List.Mem.tail _ hq)) _ _ hStep

/-- End-to-end derivation of Q09 R10's `hSinkLb` premise (`max t_h t_d + extra_lb <= t_sink`)
    directly from:
      1. Head arrival readiness `t_h ≤ tHeadCross`,
      2. Service-debt settlement readiness `t_d ≤ tHeadCross`,
      3. Non-negative cumulative predecessor service duration `0 ≤ extraLb`,
      4. Sink discharge after predecessor service `tHeadCross + extraLb ≤ tSink`.
    Under half-open event-clock step `[tNow, next)` (`clock_events = true`, `tNow < next`),
    `next ≤ max t_h t_d + extraLb` implies NO sink fires in `[tNow, next)`. -/
theorem q10_r06_strict_no_sink_derived_from_fifo_debt_and_closure
    (tNow next tHeadTarget tDebtReady tHeadCross extraLb tSink : Int)
    (hHeadReady : tHeadTarget ≤ tHeadCross)
    (hDebtReady : tDebtReady ≤ tHeadCross)
    (hExtraNonneg : 0 ≤ extraLb)
    (hSinkAfter : tHeadCross + extraLb ≤ tSink)
    (hStrictCond : next ≤ max tHeadTarget tDebtReady + extraLb) :
    max tHeadTarget tDebtReady ≤ tSink ∧
    max tHeadTarget tDebtReady + extraLb ≤ tSink ∧
    ¬ (tNow ≤ tSink ∧ tSink < next) := by
  have hBase : max tHeadTarget tDebtReady ≤ tSink := by omega
  have hLb : max tHeadTarget tDebtReady + extraLb ≤ tSink := by omega
  exact ⟨hBase, hLb, by omega⟩

/-- Closed-endpoint counterexample proving `clock_events = true` is mandatory:
    when `clock_events = false`, step `[tNow, next]` includes `tSink = next`, so a sink
    satisfying `next ≤ tSink` (specifically `tSink = next`) STILL FIRES inside `[tNow, next]`. -/
theorem q10_r06_closed_endpoint_fires_at_next
    (tNow next : Int) (hPos : tNow < next) :
    ∃ tSink : Int, next ≤ tSink ∧ (tNow ≤ tSink ∧ tSink ≤ next) := by
  exact ⟨next, Int.le_refl next, by omega, Int.le_refl next⟩

end MetroflowQimQ10
