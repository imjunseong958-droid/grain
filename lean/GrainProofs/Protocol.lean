/-!
# GRAIN Protocol & Workspace Invariants

Machine-checked theorems for:
1. `PastEnd` frame clamping (`Held`, `Loop`, `PingPong`) in `grain_protocol::math::clock`.
2. Bounded `Recent` LRU capacity invariants in `grain_protocol::recent`.
-/

namespace GrainProofs.Protocol

/-- Exact mirror of `grain_protocol::math::clock::PastEnd::Held`. -/
def heldFrame (frame : Int) (frames : Nat) : Int :=
  if frames = 0 then 0
  else if frame < 0 then 0
  else if frame ≥ ((frames - 1 : Nat) : Int) then ((frames - 1 : Nat) : Int)
  else frame

/-- Exact mirror of `grain_protocol::math::clock::PastEnd::Loop`. -/
def loopFrame (frame : Int) (frames : Nat) : Int :=
  if frames = 0 then 0
  else frame.emod (frames : Int)

/-- Exact mirror of `grain_protocol::math::clock::PastEnd::PingPong`. -/
def pingPongFrame (frame : Int) (frames : Nat) : Int :=
  if frames ≤ 1 then 0
  else
    let period : Int := (((frames - 1) * 2 : Nat) : Int)
    let r := frame.emod period
    if r < (frames : Int) then r else period - r

theorem heldFrame_nonneg (frame : Int) (frames : Nat) :
    0 ≤ heldFrame frame frames := by
  unfold heldFrame
  split
  · omega
  · split
    · omega
    · split <;> omega

theorem heldFrame_lt {frames : Nat} (hf : 0 < frames) (frame : Int) :
    heldFrame frame frames < (frames : Int) := by
  unfold heldFrame
  have hne : frames ≠ 0 := by omega
  simp only [hne, ↓reduceIte]
  split
  · omega
  · split <;> omega

theorem heldFrame_idempotent (frame : Int) (frames : Nat) :
    heldFrame (heldFrame frame frames) frames = heldFrame frame frames := by
  unfold heldFrame
  by_cases h0 : frames = 0
  · simp [h0]
  · simp only [h0, ↓reduceIte]
    by_cases hlt : frame < 0
    · simp [hlt]
    · by_cases hge : frame ≥ ((frames - 1 : Nat) : Int)
      · have hnn : ¬ (((frames - 1 : Nat) : Int) < 0) := by omega
        simp [hlt, hge, hnn]
      · simp [hlt, hge]

theorem heldFrame_mono {f1 f2 : Int} (h : f1 ≤ f2) (frames : Nat) :
    heldFrame f1 frames ≤ heldFrame f2 frames := by
  unfold heldFrame
  by_cases h0 : frames = 0
  · simp [h0]
  · simp only [h0, ↓reduceIte]
    by_cases h1 : f1 < 0 <;> by_cases h2 : f2 < 0 <;>
    by_cases g1 : f1 ≥ ((frames - 1 : Nat) : Int) <;>
    by_cases g2 : f2 ≥ ((frames - 1 : Nat) : Int) <;>
    simp [h1, h2, g1, g2] <;> omega

theorem loopFrame_bounds {frames : Nat} (hf : 0 < frames) (frame : Int) :
    0 ≤ loopFrame frame frames ∧ loopFrame frame frames < (frames : Int) := by
  unfold loopFrame
  have hne : frames ≠ 0 := by omega
  simp only [hne, ↓reduceIte]
  have hpos : (0 : Int) < (frames : Int) := by omega
  exact ⟨Int.emod_nonneg frame (by omega), Int.emod_lt_of_pos frame hpos⟩

theorem pingPongFrame_bounds {frames : Nat} (hf : 0 < frames) (frame : Int) :
    0 ≤ pingPongFrame frame frames ∧ pingPongFrame frame frames < (frames : Int) := by
  unfold pingPongFrame
  by_cases h1 : frames ≤ 1
  · simp only [h1, ↓reduceIte]
    omega
  · simp only [h1, ↓reduceIte]
    have hperiod_pos : (0 : Int) < (((frames - 1) * 2 : Nat) : Int) := by omega
    have hr0 : 0 ≤ frame.emod (((frames - 1) * 2 : Nat) : Int) :=
      Int.emod_nonneg frame (by omega)
    have hr1 : frame.emod (((frames - 1) * 2 : Nat) : Int) < (((frames - 1) * 2 : Nat) : Int) :=
      Int.emod_lt_of_pos frame hperiod_pos
    split <;> omega

/-- Bounded LRU insertion length transition (`grain_protocol::recent::Recent`). -/
def recentInsertLen (len cap : Nat) (alreadyPresent : Bool) : Nat :=
  if cap = 0 then 0
  else if alreadyPresent then min len cap
  else if len < cap then len + 1
  else cap

theorem recentInsertLen_le_cap (len cap : Nat) (present : Bool) :
    recentInsertLen len cap present ≤ cap := by
  unfold recentInsertLen
  split
  · omega
  · split
    · omega
    · split <;> omega

theorem recentInsertLen_zero_cap (len : Nat) (present : Bool) :
    recentInsertLen len 0 present = 0 := by
  unfold recentInsertLen
  simp

theorem recentInsertLen_preserves_pos {len cap : Nat} (hc : 0 < cap) (present : Bool)
    (hlen : 0 < len) : 0 < recentInsertLen len cap present := by
  unfold recentInsertLen
  have hne : cap ≠ 0 := by omega
  simp only [hne, ↓reduceIte]
  split
  · omega
  · split <;> omega

end GrainProofs.Protocol
