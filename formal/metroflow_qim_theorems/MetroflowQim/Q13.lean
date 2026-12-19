/- Conditional order arguments on ranks of nonnegative finite representations.
   The Rust tests separately check how operations realize these premises. -/
namespace MetroflowQimQ13

def Increasing (f : Nat → Nat) := ∀ a b, a ≤ b → f a ≤ f b

theorem prefix_cost (cost : Nat → Nat) (mono : Increasing cost)
    (steps : List (Nat → Nat)) (safe : ∀ f ∈ steps, ∀ x, x ≤ f x) (t : Nat) :
    cost t ≤ cost (steps.foldl (fun x f => f x) t) := by
  induction steps generalizing t with
  | nil => exact Nat.le_refl _
  | cons f fs ih =>
    exact Nat.le_trans (mono _ _ (safe f (by simp) t))
      (ih (fun g hg => safe g (by simp [hg])) (f t))

theorem envelope (e a : Nat → Nat) (mono : Increasing e)
    (relax : ∀ t, e t ≤ a t) (x t : Nat) (h : x ≤ t) :
    e x ≤ a t := Nat.le_trans (mono x t h) (relax t)

theorem prune (bound incumbent completion : Nat)
    (sound : bound ≤ completion) (cut : incumbent ≤ bound) :
    ¬ completion < incumbent := by omega

theorem interruption (best upper parent heap : Nat)
    (legal : best ≤ upper)
    (cover : best = upper ∨ parent ≤ best ∨ heap ≤ best) :
    min upper (min parent heap) ≤ best ∧ best ≤ upper := by omega

theorem exhausted (best upper : Nat) (legal : best ≤ upper)
    (excluded : ¬ best < upper) : best = upper := by omega

theorem walk_suffix (suffix : Nat → Nat) (x y : Nat) (same : x = y) :
    suffix x = suffix y := congrArg suffix same

end MetroflowQimQ13
