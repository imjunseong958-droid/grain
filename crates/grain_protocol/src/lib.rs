//! Wire protocol between GRAIN and GAUGE.

mod author;
mod canonical;
mod edit;
mod error;
pub mod math;
pub mod named;
pub mod permissions;
pub mod recent;
mod render;
mod request;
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
pub use edit::{
    EditKey, EditOp, EditParam, EditWarp, EditWarpKnot, GeneratorSpec, MaskOutline, RateSpec,
    SpeedKeySpec, TrimSide,
};
pub use error::{ErrorCode, RuntimeError};
pub use math::Interp;
pub use named::Unnamed;
pub use recent::Recent;
pub use render::{RenderJob, RenderRange, StartRenderOptions, MAX_RENDER_RANGE_SECONDS};
pub use request::{validate_actor, RequestEnvelope, RuntimeRequest, RuntimeResponse};
pub use state::{
    FileChange, PendingProposal, Preimage, ProposalEntry, ProposalFreshness, ProposalVersion,
    StateSnapshot, MAX_PROPOSALS, SOURCE_VERSION,
};
pub use status::{ProjectionStatus, ProposalStatus, RenderCodec, RenderQuality, RenderStatus};
pub use view::{
    TimelineView, ViewClip, ViewEffect, ViewKey, ViewMarker, ViewMask, ViewObserverCut,
    ViewOutline, ViewOutlineKey, ViewOutputGraph, ViewOutputKernelOp, ViewOutputOverlay, ViewParam,
    ViewParamDef, ViewSequence, ViewSource, ViewSpeedKey, ViewTake, ViewTrack, ViewTrackKind,
    ViewTransition, ViewWarp, ViewWarpKnot, ViewWorld,
};
pub use wire_types::{
    AttrColumnSummary, AttrType, AttrValue, CreatedProject, Focus, FocusScope, GenerationSettings,
    GeoSpreadsheet, GitTools, GroupSummary, ListedModel, LocalModelsSettings, ManifoldReport,
    OpenAiApiMode, Pass, ProviderName, ProviderSettings, FRAME_SLOT_MAGIC,
};
