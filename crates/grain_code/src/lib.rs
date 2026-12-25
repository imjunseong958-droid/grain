//! Zed-inspired coding workspace foundation for GRAIN.
//!
//! Keeps GRAIN equally capable as a native coding app and a 4D studio:
//! - Workspace directory tree scanning (ignoring VCS/build caches).
//! - Multi-tab text/code buffer management with dirty tracking & atomic save.
//! - Language detection (Rust, Python/`gpy`, `.gauge`, `.gpreset`, WGSL, JSON, TOML, Markdown).
//! - Cross-file text search.
//! - Pluggable external CLI / agent runner abstraction (`AgentRunner`), supporting external
//!   CLIs (Claude Code, Codex) today and swappable to a first-party native CLI later.
//! - Direct `gpy` script execution against an installed `gauge` engine binary.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Programming / authoring language detected from a file path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Rust,
    Python,
    GaugeDoc,
    GaugePreset,
    Wgsl,
    Toml,
    Json,
    Markdown,
    Shell,
    TypeScript,
    JavaScript,
    PlainText,
}

impl Language {
    pub fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
            "rs" => Self::Rust,
            "py" | "pyi" => Self::Python,
            "gauge" => Self::GaugeDoc,
            "gpreset" => Self::GaugePreset,
            "wgsl" => Self::Wgsl,
            "toml" => Self::Toml,
            "json" | "jsonl" => Self::Json,
            "md" | "markdown" => Self::Markdown,
            "sh" | "bash" | "zsh" => Self::Shell,
            "ts" | "tsx" => Self::TypeScript,
            "js" | "jsx" | "mjs" => Self::JavaScript,
            _ => Self::PlainText,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Python => "Python (gpy)",
            Self::GaugeDoc => "GAUGE IR",
            Self::GaugePreset => "GAUGE Preset",
            Self::Wgsl => "WGSL",
            Self::Toml => "TOML",
            Self::Json => "JSON",
            Self::Markdown => "Markdown",
            Self::Shell => "Shell",
            Self::TypeScript => "TypeScript",
            Self::JavaScript => "JavaScript",
            Self::PlainText => "Plain Text",
        }
    }
}

/// One node in a workspace file tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeEntry {
    pub relative_path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub language: Option<Language>,
}

/// An open editable code buffer inside [`CodeWorkspace`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeBuffer {
    pub path: PathBuf,
    pub language: Language,
    pub text: String,
    pub dirty: bool,
    pub cursor_line: usize,
    pub cursor_col: usize,
}

impl CodeBuffer {
    pub fn open(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("failed to open {}: {e}", path.display()))?;
        Ok(Self {
            path: path.to_path_buf(),
            language: Language::from_path(path),
            text,
            dirty: false,
            cursor_line: 1,
            cursor_col: 1,
        })
    }

    pub fn set_text(&mut self, next: String) {
        if self.text != next {
            self.text = next;
            self.dirty = true;
        }
    }

    pub fn save(&mut self) -> Result<(), String> {
        grain_paths::write_replacing(&self.path, self.text.as_bytes())
            .map_err(|e| format!("failed to save {}: {e}", self.path.display()))?;
        self.dirty = false;
        Ok(())
    }

    pub fn line_count(&self) -> usize {
        self.text.lines().count().max(1)
    }
}

/// One text search hit across workspace files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub relative_path: PathBuf,
    pub line_number: usize,
    pub line_text: String,
}

/// Directories skipped during workspace indexing and search.
const IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    ".mypy_cache",
    ".pytest_cache",
    ".gauge-cache",
    ".grain-cache",
];

/// A coding workspace rooted at a project folder (works for both normal code repos and
/// `.gauge` 4D worlds).
#[derive(Clone, Debug)]
pub struct CodeWorkspace {
    root: PathBuf,
    buffers: BTreeMap<PathBuf, CodeBuffer>,
    active: Option<PathBuf>,
}

impl CodeWorkspace {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            buffers: BTreeMap::new(),
            active: None,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// True when this workspace root contains a `project.gauge` 4D project document.
    pub fn has_gauge_project(&self) -> bool {
        self.root.join("project.gauge").is_file()
    }

    /// Walk the workspace up to `max_entries` sorted entries (directories first per level).
    pub fn tree(&self, max_entries: usize) -> Vec<TreeEntry> {
        let mut out = Vec::new();
        walk_dir(&self.root, &self.root, max_entries, &mut out);
        out
    }

    /// Open (or focus) a file relative to the workspace root.
    pub fn open_file(&mut self, relative: &Path) -> Result<&CodeBuffer, String> {
        let full = resolve_inside(&self.root, relative)?;
        if !self.buffers.contains_key(&full) {
            let buf = CodeBuffer::open(&full)?;
            self.buffers.insert(full.clone(), buf);
        }
        self.active = Some(full.clone());
        Ok(self.buffers.get(&full).expect("inserted buffer"))
    }

    pub fn active_buffer(&self) -> Option<&CodeBuffer> {
        self.active.as_ref().and_then(|p| self.buffers.get(p))
    }

    pub fn active_buffer_mut(&mut self) -> Option<&mut CodeBuffer> {
        self.active.as_ref().and_then(|p| self.buffers.get_mut(p))
    }

    pub fn open_tabs(&self) -> Vec<&Path> {
        self.buffers.keys().map(PathBuf::as_path).collect()
    }

    pub fn close_file(&mut self, path: &Path) {
        self.buffers.remove(path);
        if self.active.as_deref() == Some(path) {
            self.active = self.buffers.keys().next().cloned();
        }
    }

    pub fn save_all(&mut self) -> Result<usize, String> {
        let mut saved = 0;
        for buf in self.buffers.values_mut() {
            if buf.dirty {
                buf.save()?;
                saved += 1;
            }
        }
        Ok(saved)
    }

    /// Simple case-insensitive substring search across UTF-8 text files under the workspace.
    pub fn search(&self, query: &str, max_hits: usize) -> Vec<SearchHit> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() || max_hits == 0 {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for entry in self.tree(4096) {
            if entry.is_dir {
                continue;
            }
            let full = self.root.join(&entry.relative_path);
            let Ok(meta) = fs::metadata(&full) else {
                continue;
            };
            if meta.len() > 2 * 1024 * 1024 {
                continue;
            }
            let Ok(text) = fs::read_to_string(&full) else {
                continue;
            };
            for (idx, line) in text.lines().enumerate() {
                if line.to_lowercase().contains(&needle) {
                    hits.push(SearchHit {
                        relative_path: entry.relative_path.clone(),
                        line_number: idx + 1,
                        line_text: line.chars().take(240).collect(),
                    });
                    if hits.len() >= max_hits {
                        return hits;
                    }
                }
            }
        }
        hits
    }
}

fn resolve_inside(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let candidate = if relative.is_absolute() {
        relative.to_path_buf()
    } else {
        root.join(relative)
    };
    let canon_root = grain_paths::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let canon_cand = grain_paths::canonicalize(&candidate).unwrap_or(candidate);
    if !canon_cand.starts_with(&canon_root) {
        return Err(format!(
            "path {} escapes workspace root {}",
            canon_cand.display(),
            canon_root.display()
        ));
    }
    Ok(canon_cand)
}

fn walk_dir(root: &Path, dir: &Path, max_entries: usize, out: &mut Vec<TreeEntry>) {
    if out.len() >= max_entries {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| {
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        (!is_dir, e.file_name())
    });
    for entry in entries {
        if out.len() >= max_entries {
            return;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir && IGNORED_DIRS.contains(&name.as_str()) {
            continue;
        }
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        out.push(TreeEntry {
            relative_path: rel,
            name,
            is_dir,
            language: if is_dir {
                None
            } else {
                Some(Language::from_path(&path))
            },
        });
        if is_dir {
            walk_dir(root, &path, max_entries, out);
        }
    }
}

/// Pluggable CLI / Agent runner descriptor.
///
/// Today GRAIN attaches external coding CLIs (Claude Code, Codex) and later swaps cleanly
/// to a first-party native CLI agent through the exact same interface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum CliAgentBackend {
    ClaudeCode {
        #[serde(default)]
        binary: Option<PathBuf>,
    },
    Codex {
        #[serde(default)]
        binary: Option<PathBuf>,
    },
    /// First-party or custom CLI runner (`binary` + optional prefix arguments).
    Custom {
        name: String,
        binary: PathBuf,
        #[serde(default)]
        args: Vec<String>,
    },
}

/// Outcome of invoking a CLI agent or `gpy` script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl From<Output> for RunResult {
    fn from(out: Output) -> Self {
        Self {
            exit_code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }
}

/// Trait implemented by any pluggable CLI coding agent attached to GRAIN.
pub trait AgentRunner: Send + Sync {
    fn id(&self) -> &str;
    fn binary_path(&self) -> PathBuf;
    fn run_prompt(&self, workspace: &Path, prompt: &str) -> Result<RunResult, String>;
}

impl AgentRunner for CliAgentBackend {
    fn id(&self) -> &str {
        match self {
            Self::ClaudeCode { .. } => "claude-code",
            Self::Codex { .. } => "codex",
            Self::Custom { name, .. } => name.as_str(),
        }
    }

    fn binary_path(&self) -> PathBuf {
        match self {
            Self::ClaudeCode { binary } => {
                binary.clone().unwrap_or_else(|| PathBuf::from("claude"))
            }
            Self::Codex { binary } => binary.clone().unwrap_or_else(|| PathBuf::from("codex")),
            Self::Custom { binary, .. } => binary.clone(),
        }
    }

    fn run_prompt(&self, workspace: &Path, prompt: &str) -> Result<RunResult, String> {
        let bin = self.binary_path();
        let mut cmd = Command::new(&bin);
        cmd.current_dir(workspace);
        match self {
            Self::ClaudeCode { .. } => {
                cmd.args(["-p", prompt]);
            }
            Self::Codex { .. } => {
                cmd.args(["exec", prompt]);
            }
            Self::Custom { args, .. } => {
                cmd.args(args);
                cmd.arg(prompt);
            }
        }
        cmd.output().map(RunResult::from).map_err(|e| {
            format!(
                "failed to run agent `{}` ({}): {e}",
                self.id(),
                bin.display()
            )
        })
    }
}

/// Run a `gpy` Python script against the active workspace using `gauge` (if present) or `python3`.
pub fn run_gpy_script(workspace: &Path, script: &Path) -> Result<RunResult, String> {
    if let Some(gauge) = grain_paths::find_gauge(None) {
        let mut cmd = Command::new(&gauge);
        cmd.current_dir(workspace)
            .args(["python", "--dir"])
            .arg(workspace)
            .arg(script);
        return cmd
            .output()
            .map(RunResult::from)
            .map_err(|e| format!("failed to run gauge python ({}): {e}", gauge.display()));
    }
    let mut cmd = Command::new("python3");
    cmd.current_dir(workspace).arg(script);
    cmd.output()
        .map(RunResult::from)
        .map_err(|e| format!("failed to run python3 {}: {e}", script.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_tree_buffers_and_search() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("scene.py"),
            "import gpy\nworld = gpy.World()\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("project.gauge"),
            "gauge 2\nproject name=\"Demo\"\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("target")).unwrap();
        fs::write(dir.path().join("target/ignored.rs"), "should not appear").unwrap();

        let mut ws = CodeWorkspace::new(dir.path());
        assert!(ws.has_gauge_project());

        let tree = ws.tree(100);
        assert!(tree
            .iter()
            .any(|e| e.name == "scene.py" && e.language == Some(Language::Python)));
        assert!(tree
            .iter()
            .any(|e| e.name == "project.gauge" && e.language == Some(Language::GaugeDoc)));
        assert!(!tree.iter().any(|e| e.name == "ignored.rs"));

        let buf = ws.open_file(Path::new("scene.py")).unwrap();
        assert_eq!(buf.line_count(), 2);
        ws.active_buffer_mut()
            .unwrap()
            .set_text("import gpy\n# updated\n".into());
        assert_eq!(ws.save_all().unwrap(), 1);

        let hits = ws.search("updated", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line_number, 2);
    }

    #[test]
    fn custom_cli_agent_runner_executes_pluggably() {
        let dir = tempfile::tempdir().unwrap();
        let runner = CliAgentBackend::Custom {
            name: "echo-cli".into(),
            binary: PathBuf::from("echo"),
            args: vec!["--agent".into()],
        };
        let out = runner.run_prompt(dir.path(), "hello grain").unwrap();
        assert_eq!(out.exit_code, 0);
        assert!(out.stdout.contains("--agent hello grain"));
    }
}
