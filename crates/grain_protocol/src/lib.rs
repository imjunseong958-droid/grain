//! Wire protocol between GRAIN and GAUGE (`WIRE_VERSION = 3`).

mod author;
mod canonical;
mod edit;
mod error;
pub mod named;
pub mod permissions;
pub mod recent;
mod render;
mod state;
mod status;
mod view;
pub mod wire_types;

pub const TOOL_NAMES: &[&str] = &["observe", "python", "produce"];

pub const FORMER_TOOL_NAMES: &[&str] = &[
    "look", "edit", "render", "make", "run", "solve", "tx", "script",
];

pub use author::{Author, AuthorKind};
pub use canonical::{canonical_json, canonicalize_json, to_canonical_json_string};
pub use edit::{EditOp, EditWarp, EditWarpKnot, RateSpec};
pub use error::{ErrorCode, RuntimeError};
pub use named::Unnamed;
pub use recent::Recent;
pub use render::{RenderJob, RenderRange, StartRenderOptions, MAX_RENDER_RANGE_SECONDS};
pub use state::{
    FileChange, PendingProposal, Preimage, ProposalEntry, ProposalFreshness, ProposalVersion,
    StateSnapshot, MAX_PROPOSALS, SOURCE_VERSION,
};
pub use status::{ProjectionStatus, ProposalStatus, RenderCodec, RenderQuality, RenderStatus};
pub use view::{
    TimelineView, ViewClip, ViewEffect, ViewObserverCut, ViewOutputGraph, ViewOutputKernelOp,
    ViewOutputOverlay, ViewParam, ViewSequence, ViewSource, ViewTrack, ViewTrackKind,
    ViewTransition, ViewWarp, ViewWarpKnot, ViewWorld,
};
pub use wire_types::{
    AttrColumnSummary, AttrType, AttrValue, CreatedProject, Focus, FocusScope, GenerationSettings,
    GeoSpreadsheet, GitTools, GroupSummary, ListedModel, LocalModelsSettings, ManifoldReport,
    OpenAiApiMode, Pass, ProviderName, ProviderSettings, FRAME_SLOT_MAGIC,
};
