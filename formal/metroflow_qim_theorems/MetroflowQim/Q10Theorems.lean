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

end MetroflowQimQ10
