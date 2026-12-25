# GRAIN

**GRAIN** is a native GPUI 4D Studio & Agentic Coding App powered by [GAUGE](https://github.com/imjunseong958-droid/industrial-kerf) (4D spacetime engine + `gpy`), [GEODE](https://github.com/imjunseong958-droid/geode), and [GLINT](https://github.com/imjunseong958-droid/glint).

## Architecture

GRAIN intentionally links **zero physics, compositor, or FFmpeg crates**. All 4D simulation, optics, acoustics, and rendering live in the external **GAUGE** engine (`gauge`, `gauged`, `gauge-bridge`, `gauge-mcp`), while GRAIN owns the native desktop studio, coding workspace, pluggable CLI/agent layer, daemon, and unified MCP hub:

- **`grain` (`apps/grain`)**: Native GPUI Desktop Studio & Coding App (`grain_state`, `grain_ui`, `grain_session`, `grain_stage`, `grain_sidebar`, `grain_chat`, `grain_launcher`, `grain_code`).
- **`grain_bridge` (`crates/grain_bridge`)**: Out-of-process JSON-lines wire client (`WIRE_VERSION = 3`) + atomic file-backed RGBA8 frame slot (`GFM1` in `/dev/shm` or `$TMPDIR`) connecting to `gauge-bridge`, plus command registry, OS keychain, and release updater.
- **`grain_code` (`crates/grain_code`)**: Zed-inspired coding workspace (file tree, multi-tab code buffers, search, `gpy` script runner) and pluggable `AgentRunner` trait (external Claude Code / Codex today; swappable to a first-party native CLI later).
- **`grain-cli` (`apps/grain-cli`)**: Product CLI & pluggable coding agent launcher; forwards 4D engine commands to `gauge`.
- **`graind` (`apps/graind`)**: Workspace daemon coordinating coding sessions and delegating `.gauge` projects to `gauged`.
- **`grain-mcp` (`apps/grain-mcp`)**: Unified MCP stdio server exposing workspace coding tools and proxying `gauge-mcp` (`observe`, `python`, `produce`) when attached to a `.gauge` project.

## Build and Run

On Linux, install GPUI/Vulkan system libraries:

```bash
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libxcb1-dev \
  libx11-xcb-dev libfontconfig-dev libfreetype-dev libvulkan1 mesa-vulkan-drivers
```

Build and test the full workspace (no FFmpeg or physics engine required to compile GRAIN):

```bash
cargo build --release -p grain -p grain-cli -p graind -p grain-mcp
cargo test --workspace
(cd lean && lake build && lake test)
```

At runtime, GRAIN discovers the external GAUGE engine binaries via `GAUGE_BRIDGE_BIN`, `GAUGE_BIN`, `GAUGED_BIN`, `GAUGE_MCP_BIN`, `~/.gauge/bin/`, or `PATH`.

## License

Licensed under the **PolyForm Noncommercial License 1.0.0** ([LICENSE](LICENSE)) for noncommercial use; commercial use requires a separate license.
