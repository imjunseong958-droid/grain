/-!
# GRAIN Atomic `GFM1` RGBA8 Frame-Slot Invariants

Machine-checked bounds, alignment, and monotonicity theorems for GRAIN's out-of-process
`GFM1` RGBA8 frame slot (`crates/grain_bridge/src/lib.rs` <-> `gauge-bridge --frame-slot`).
-/

namespace GrainProofs.FrameSlot

/-- Fixed binary header size of a `GFM1` frame slot:
    `magic (4B) + seq (8B) + width (4B) + height (4B) + time (8B) = 28B`. -/
def headerBytes : Nat := 4 + 8 + 4 + 4 + 8

/-- RGBA8 channels per pixel. -/
def channelsPerPixel : Nat := 4

/-- Byte length of the RGBA8 pixel payload for a `width x height` frame. -/
def payloadBytes (width height : Nat) : Nat :=
  width * height * channelsPerPixel

/-- Total serialized byte length of a `GFM1` frame slot buffer. -/
def totalBytes (width height : Nat) : Nat :=
  headerBytes + payloadBytes width height

/-- Byte offset of channel `c` at pixel `(x, y)` inside a `GFM1` buffer. -/
def pixelChannelOffset (width x y c : Nat) : Nat :=
  headerBytes + (y * width + x) * channelsPerPixel + c

theorem headerBytes_eq : headerBytes = 28 := rfl

theorem payloadBytes_mod_four (width height : Nat) :
    payloadBytes width height % 4 = 0 := by
  unfold payloadBytes channelsPerPixel
  omega

theorem totalBytes_ge_header (width height : Nat) :
    headerBytes ≤ totalBytes width height := by
  unfold totalBytes
  omega

theorem totalBytes_zero_width (height : Nat) :
    totalBytes 0 height = headerBytes := by
  unfold totalBytes payloadBytes
  simp

theorem totalBytes_zero_height (width : Nat) :
    totalBytes width 0 = headerBytes := by
  unfold totalBytes payloadBytes
  simp

theorem pixel_linear_index_lt {width height x y : Nat}
    (hx : x < width) (hy : y < height) :
    y * width + x < width * height := by
  have h1 : y + 1 ≤ height := hy
  have h2 : (y + 1) * width ≤ height * width := Nat.mul_le_mul_right width h1
  have h3 : y * width + x < (y + 1) * width := by
    rw [Nat.add_mul, Nat.one_mul]
    omega
  rw [Nat.mul_comm height width] at h2
  omega

theorem pixelChannelOffset_in_bounds {width height x y c bufLen : Nat}
    (hx : x < width) (hy : y < height) (hc : c < channelsPerPixel)
    (hbuf : totalBytes width height ≤ bufLen) :
    pixelChannelOffset width x y c < bufLen := by
  unfold pixelChannelOffset totalBytes payloadBytes at *
  have hlin : y * width + x + 1 ≤ width * height := pixel_linear_index_lt hx hy
  have hmul : (y * width + x + 1) * channelsPerPixel ≤ width * height * channelsPerPixel :=
    Nat.mul_le_mul_right channelsPerPixel hlin
  have hstep : (y * width + x) * channelsPerPixel + c < (y * width + x + 1) * channelsPerPixel := by
    have hexp : (y * width + x + 1) * channelsPerPixel =
        (y * width + x) * channelsPerPixel + channelsPerPixel := by
      rw [Nat.add_mul, Nat.one_mul]
    omega
  omega

theorem frame_seq_strictly_increasing (seq : Nat) : seq < seq + 1 := by
  omega

theorem frame_seq_transitive {a b c : Nat} (hab : a < b) (hbc : b < c) : a < c := by
  omega

theorem totalBytes_mono_width {w1 w2 h : Nat} (hw : w1 ≤ w2) :
    totalBytes w1 h ≤ totalBytes w2 h := by
  unfold totalBytes payloadBytes
  have hmul1 : w1 * h ≤ w2 * h := Nat.mul_le_mul_right h hw
  have hmul2 : w1 * h * channelsPerPixel ≤ w2 * h * channelsPerPixel :=
    Nat.mul_le_mul_right channelsPerPixel hmul1
  omega

theorem totalBytes_mono_height {w h1 h2 : Nat} (hh : h1 ≤ h2) :
    totalBytes w h1 ≤ totalBytes w h2 := by
  unfold totalBytes payloadBytes
  have hmul1 : w * h1 ≤ w * h2 := Nat.mul_le_mul_left w hh
  have hmul2 : w * h1 * channelsPerPixel ≤ w * h2 * channelsPerPixel :=
    Nat.mul_le_mul_right channelsPerPixel hmul1
  omega

end GrainProofs.FrameSlot
