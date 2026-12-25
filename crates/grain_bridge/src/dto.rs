//! Pure wire request DTOs for conversations, captions, effect previews, and exports.

use grain_protocol::{RenderCodec, RenderQuality};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

pub mod conversations {
    use super::*;

    fn yes() -> bool {
        true
    }

    #[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
    #[serde(tag = "action", rename_all = "snake_case")]
    pub enum Request {
        List,
        Open {
            id: String,
        },
        Archive {
            id: String,
            #[serde(default = "yes")]
            archived: bool,
        },
        Rename {
            id: String,
            title: String,
        },
        Delete {
            id: String,
        },
    }
}

pub mod paperwork {
    use super::*;

    #[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
    pub struct CaptionsRequest {
        pub format: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub sequence: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub track: Option<String>,
    }
}

pub mod previews {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    #[serde(untagged)]
    pub enum PreviewEffect {
        Id(String),
        Params {
            fx: String,
            #[serde(default)]
            params: Map<String, Json>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            key: Option<String>,
        },
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct Request {
        #[serde(default)]
        pub clip: String,
        #[serde(default)]
        pub at: f64,
        pub effects: Vec<PreviewEffect>,
        pub width: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub key: Option<String>,
    }
}

pub mod queue {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct ExportRequest {
        pub quality: RenderQuality,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub codec: Option<RenderCodec>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub sequence: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub output: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub name: Option<String>,
    }
}
