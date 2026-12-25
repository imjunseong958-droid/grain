//! Wire-compatible DTOs shared between GRAIN and GAUGE over the bridge JSON-lines protocol.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Binary frame slot magic header (`GFM1`: Gauge Frame v1).
pub const FRAME_SLOT_MAGIC: &[u8; 4] = b"GFM1";

/// Rendered pass selector matching GAUGE's AOV / diagnostic passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pass {
    #[default]
    Picture,
    Ids,
    Depth,
    Relative,
    Normals,
    Motion,
    Clay,
    Cue,
}

impl Pass {
    pub const ALL: [Self; 8] = [
        Self::Picture,
        Self::Ids,
        Self::Depth,
        Self::Relative,
        Self::Normals,
        Self::Motion,
        Self::Clay,
        Self::Cue,
    ];

    pub fn in_a_still(self) -> bool {
        !matches!(self, Self::Motion)
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "picture" => Some(Self::Picture),
            "ids" => Some(Self::Ids),
            "depth" => Some(Self::Depth),
            "relative" => Some(Self::Relative),
            "normals" => Some(Self::Normals),
            "motion" => Some(Self::Motion),
            "clay" => Some(Self::Clay),
            "cue" => Some(Self::Cue),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Picture => "picture",
            Self::Ids => "ids",
            Self::Depth => "depth",
            Self::Relative => "relative",
            Self::Normals => "normals",
            Self::Motion => "motion",
            Self::Clay => "clay",
            Self::Cue => "cue",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Picture => "Picture",
            Self::Ids => "Ids",
            Self::Depth => "Depth",
            Self::Relative => "Relative",
            Self::Normals => "Normals",
            Self::Motion => "Motion",
            Self::Clay => "Clay",
            Self::Cue => "Cue",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttrType {
    Float,
    Vec2,
    Vec3,
    Vec4,
    Int,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum AttrValue {
    Float(f64),
    Vec2([f64; 2]),
    Vec3([f64; 3]),
    Vec4([f64; 4]),
    Int(i64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttrColumnSummary {
    pub name: String,
    pub attr_type: AttrType,
    pub len: usize,
    pub sample: Vec<AttrValue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupSummary {
    pub name: String,
    pub active: usize,
    pub total: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifoldReport {
    pub point_count: usize,
    pub edge_count: usize,
    pub face_count: usize,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub inconsistent_winding_edges: usize,
    pub euler_characteristic: i64,
    pub watertight: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoSpreadsheet {
    pub point_count: usize,
    pub vertex_count: usize,
    pub prim_count: usize,
    pub polygon_count: usize,
    pub polyline_count: usize,
    pub bounds: Option<([f64; 3], [f64; 3])>,
    pub manifold: ManifoldReport,
    pub content_hash: String,
    pub detail: BTreeMap<String, AttrValue>,
    pub point_attrs: Vec<AttrColumnSummary>,
    pub vertex_attrs: Vec<AttrColumnSummary>,
    pub prim_attrs: Vec<AttrColumnSummary>,
    pub point_groups: Vec<GroupSummary>,
    pub prim_groups: Vec<GroupSummary>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ListedModel {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub more: Map<String, Value>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderName {
    Anthropic,
    Openai,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenAiApiMode {
    Chat,
    Responses,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusScope {
    Clip,
    Range,
    Sequence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Focus {
    pub scope: FocusScope,
    #[serde(default)]
    pub clip: Option<String>,
    pub from_frame: i64,
    pub to_frame: i64,
}

/// Created project result from `gauge-bridge --task`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatedProject {
    pub path: PathBuf,
    pub remote: Option<String>,
    pub warnings: Vec<String>,
}

/// Installed git / GitHub CLI tooling report.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitTools {
    pub git: bool,
    pub gh: bool,
    pub gh_user: Option<String>,
}

/// Local embedded `.gmdl` model preferences kept in `~/.gauge/generation.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModelsSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glint: Option<String>,
    #[serde(default)]
    pub zero_model: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProviderSettings {
    Command {
        run: Vec<String>,
        takes: Option<Value>,
    },
}

/// Reader/writer for `~/.gauge/generation.json`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GenerationSettings {
    providers: Vec<(String, ProviderSettings)>,
    models: LocalModelsSettings,
    written: Map<String, Value>,
}

impl GenerationSettings {
    pub fn default_file() -> PathBuf {
        if let Some(over) = std::env::var_os("GAUGE_GENERATION").filter(|v| !v.is_empty()) {
            return PathBuf::from(over);
        }
        grain_paths::gauge_user_dir()
            .unwrap_or_else(|| PathBuf::from(".gauge"))
            .join("generation.json")
    }

    pub fn read(file: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(file) {
            Ok(text) => Self::parse(&text).map_err(|what| format!("{}: {what}", file.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("cannot read {}: {error}", file.display())),
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let written: Map<String, Value> = serde_json::from_str(text)
            .map_err(|error| format!("it is not a JSON object: {error}"))?;
        let mut providers = Vec::new();
        if let Some(Value::Object(named)) = written.get("providers") {
            for (name, said) in named {
                if let Some(run) = said.get("run").and_then(Value::as_array) {
                    let argv: Vec<String> = run
                        .iter()
                        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                        .collect();
                    providers.push((
                        name.clone(),
                        ProviderSettings::Command {
                            run: argv,
                            takes: said.get("takes").cloned(),
                        },
                    ));
                }
            }
        }
        let models = match written.get("models") {
            None | Some(Value::Null) => LocalModelsSettings::default(),
            Some(said) => serde_json::from_value::<LocalModelsSettings>(said.clone())
                .map_err(|error| format!("`models` is invalid: {error}"))?,
        };
        Ok(Self {
            providers,
            models,
            written,
        })
    }

    pub fn providers(&self) -> impl Iterator<Item = (&str, &ProviderSettings)> {
        self.providers.iter().map(|(n, p)| (n.as_str(), p))
    }

    pub fn local_models(&self) -> &LocalModelsSettings {
        &self.models
    }

    pub fn set_local_models(&mut self, models: LocalModelsSettings) {
        self.models = models.clone();
        if let Ok(val) = serde_json::to_value(&models) {
            self.written.insert("models".to_owned(), val);
        }
    }

    pub fn write(&self, file: &Path) -> Result<(), String> {
        let mut out = self.written.clone();
        if let Ok(val) = serde_json::to_value(&self.models) {
            out.insert("models".to_owned(), val);
        }
        let bytes = serde_json::to_vec_pretty(&Value::Object(out))
            .map_err(|e| format!("serialize generation.json: {e}"))?;
        grain_paths::write_replacing(file, &bytes)
            .map_err(|e| format!("cannot write {}: {e}", file.display()))
    }
}
