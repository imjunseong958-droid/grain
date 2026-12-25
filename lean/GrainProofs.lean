import GrainProofs.FrameSlot
import GrainProofs.Protocol

/-!
# GrainProofs

Root module importing all machine-checked GRAIN protocol, frame-slot, and workspace invariants:
- `GrainProofs.FrameSlot`: atomic `GFM1` RGBA8 frame-slot header layout, pixel bounds safety,
  and sequence monotonicity (`crates/grain_bridge/src/lib.rs`).
- `GrainProofs.Protocol`: `PastEnd` frame clamping bounds (`Held`, `Loop`, `PingPong`),
  `Held` idempotence/monotonicity, and bounded `Recent` LRU capacity invariants
  (`crates/grain_protocol`).
-/
