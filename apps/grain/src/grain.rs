//! GRAIN's native studio & coding app, drawn with GPUI.
//!
//! The window keeps no editable copy of the project: gauged owns it, the
//! bridge (`grain_bridge` <-> `gauge-bridge`) carries commands to it and its events back, and
//! [`store::EditorState`] is what those events leave. Each region of the
//! window draws from that state and sends edits back as typed operations.
//!
//! The regions are the crates under `crates/`; this one puts the window and
//! the application together from them, and gives each of their modules out
//! here too, as `grain::theme` and the rest, for the program and its
//! tests.

pub mod app;
pub mod keymap;
pub mod workspace;

pub use grain_chat::chat;
pub use grain_code as code;
pub use grain_launcher::{launcher, settings};
pub use grain_session::{artwork, commands, palette, session};
pub use grain_sidebar::sidebar;
pub use grain_stage::stage;
pub use grain_state::{changes, chip, folders, links, model, names, prefs, shortcuts, store};
pub use grain_ui::{chrome, icons, input, motion, selectable, theme, ui};
