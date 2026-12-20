/- Formal core invariants for MetroFlow Q14 (v1.5.3):
   1. Immutable graph generation and atomic rebuild preservation on error (R01).
   2. Half-open closure opening monotonicity, inflation, and idempotence (R02).
   3. Asynchronous wait-for cycle deadlock contradiction and integer Pigeonhole
      active-cycle clearance law with internal-transfer sum invariance (R04, R05).
   4. Read-only observation invariance and busrow-folding conservation (R07, R08).
   Real-number/IEEE-754 realization and city-scale invariants are audited in Rust. -/
namespace MetroflowQimQ14

/-- R01: Fallible atomic rebuild preserves the previous state/generation on error
    and advances the generation by exactly 1 with a new digest on success. -/
structure GraphHandle (α : Type) where
  generation : Nat
  digest : Nat
  value : α

def atomicRebuild {α β : Type} (h : GraphHandle α) (build : β → Option (Nat × α)) (input : β) :
    GraphHandle α :=
  match build input with
  | none => h
  | some (d, v) => { generation := h.generation + 1, digest := d, value := v }

theorem atomicRebuild_err_preserves {α β : Type} (h : GraphHandle α)
    (build : β → Option (Nat × α)) (input : β) (herr : build input = none) :
    atomicRebuild h build input = h := by
  simp [atomicRebuild, herr]

theorem atomicRebuild_ok_advances {α β : Type} (h : GraphHandle α)
    (build : β → Option (Nat × α)) (input : β) (d : Nat) (v : α)
    (hok : build input = some (d, v)) :
    (atomicRebuild h build input).generation = h.generation + 1 ∧
    (atomicRebuild h build input).digest = d := by
  simp [atomicRebuild, hok]

/-- R01: A derived cache tagged with (digest, target) is admitted iff both match the graph. -/
def cacheValid (gDigest target cDigest cTarget : Nat) : Prop :=
  cDigest = gDigest ∧ cTarget = target

theorem cache_rejects_stale_generation (g₁ g₂ t : Nat) (hne : g₁ ≠ g₂) :
    ¬ cacheValid g₂ t g₁ t := by
  intro ⟨h, _⟩
  exact hne h

/-- R02: Opening operator for a single half-open interval `[a, b)` with `a < b`. -/
def openInterval (a b t : Nat) : Nat :=
  if a ≤ t ∧ t < b then b else t

theorem openInterval_inflates (a b t : Nat) :
    t ≤ openInterval a b t := by
  unfold openInterval
  split <;> omega

theorem openInterval_mono (a b t₁ t₂ : Nat) (hle : t₁ ≤ t₂) :
    openInterval a b t₁ ≤ openInterval a b t₂ := by
  unfold openInterval
  split <;> split <;> omega

theorem openInterval_idemp (a b t : Nat) :
    openInterval a b (openInterval a b t) = openInterval a b t := by
  unfold openInterval
  by_cases h : a ≤ t ∧ t < b
  · simp [h]
  · simp [h]

/-- R04: If an earliest crossing time requires strictly more available space than
    the cell holds before any cycle vehicle moves, no crossing can occur. -/
theorem wait_for_cycle_no_first_move (avail need : Nat)
    (insufficient : avail < need)
    (moved : need ≤ avail) : False := by
  omega

/-- R05: Integer Pigeonhole Cycle-Clearance Theorem.
    If the sum of post-hole-maturity integer clearances over a non-empty list of cells
    is at least `|cs| * (fmax - 1) + 1`, then some cell has clearance `>= fmax`. -/
theorem pigeonhole_list_sum (cs : List Nat) (fmax : Nat)
    (hsum : cs.sum ≥ cs.length * (fmax - 1) + 1) :
    ∃ e ∈ cs, e ≥ fmax := by
  induction cs with
  | nil =>
    simp at hsum
  | cons x xs ih =>
    by_cases hx : x ≥ fmax
    · exact ⟨x, List.mem_cons_self .., hx⟩
    · have hxs : xs.sum ≥ xs.length * (fmax - 1) + 1 := by
        simp [List.sum_cons, List.length_cons, Nat.add_mul] at hsum
        omega
      rcases ih hxs with ⟨e, he, hge⟩
      exact ⟨e, List.mem_cons_of_mem x he, hge⟩

/-- R05: Internal transfer of an exact integer footprint `fp` between two cycle cells
    preserves their combined integer clearance identically. -/
theorem internal_transfer_preserves_clearance_sum (ei ej fp : Nat)
    (hfit : fp ≤ ej) :
    (ei + fp) + (ej - fp) = ei + ej := by
  omega

/-- R07: Read-only observation preserves physical state identically. -/
def observe {S O : Type} (proj : S → O) (s : S) : S × O := (s, proj s)

theorem observe_preserves_state {S O : Type} (proj : S → O) (s : S) :
    (observe proj s).1 = s := rfl

/-- R08: Busrow folding preserves local conservation `entered - exited = mass`. -/
theorem busrow_fold_conserves (e₁ o₁ m₁ e₂ o₂ m₂ : Nat)
    (h₁ : o₁ ≤ e₁ ∧ e₁ - o₁ = m₁)
    (h₂ : o₂ ≤ e₂ ∧ e₂ - o₂ = m₂) :
    o₁ + o₂ ≤ e₁ + e₂ ∧ (e₁ + e₂) - (o₁ + o₂) = m₁ + m₂ := by
  omega

end MetroflowQimQ14
