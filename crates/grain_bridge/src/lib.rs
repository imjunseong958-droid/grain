//! Out-of-process wire + atomic SHM RGBA8 frame client connecting GRAIN to GAUGE.
//!
//! GRAIN never links GAUGE's physics, compositor, or FFmpeg crates directly. Instead,
//! [`Bridge::open`] spawns the external `gauge-bridge` engine worker over JSON-lines
//! stdin/stdout (`WIRE_VERSION = 3`) plus an atomic file-backed RGBA8 frame slot
//! (`FRAME_SLOT_MAGIC = b"GFM1"` in `/dev/shm` or `$TMPDIR`).

#![forbid(unsafe_code)]

pub const WIRE_VERSION: u32 = 3;
pub const SERVE_MCP: &str = "--serve-mcp";
pub const REPOSITORY: &str = "https://github.com/imjunseong958-droid/grain";

mod command;
mod crash;
mod dto;
pub mod event;
mod registry;
mod secrets;
mod tasks;
mod wake;

pub use command::{AgentSettings, ChatProvider, Command, CommandName, UnnamedCommand};
pub use crash::{CrashReport, CrashReports};
pub use dto::conversations::Request as ConversationsRequest;
pub use dto::paperwork::CaptionsRequest;
pub use dto::previews::{PreviewEffect, Request as EffectPreviewsRequest};
pub use dto::queue::ExportRequest;
pub use dto::{conversations, paperwork, previews, queue};
pub use event::{Event, InteractionKind, InteractionMarker, Snapshot};
pub use grain_cloud::updates::{
    CheckOutcome, DownloadProgress, DownloadedUpdate, InstallKind, ReleaseAsset, UpdateCheck,
    UpdateRelease,
};
pub use grain_protocol::permissions::Mode;
pub use grain_protocol::{
    CreatedProject, Focus, FocusScope, GitTools, OpenAiApiMode, Pass, ProviderName,
    FRAME_SLOT_MAGIC,
};
pub use registry::{Context as CommandContext, ProposalState as CommandProposalState};
pub use tasks::{ProjectInfo, Task, TaskDone, TaskStatus};
pub use wake::Wake;

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command as ProcCommand, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use wake::Outbox;

/// One RGBA8 playback frame received from `gauge-bridge`'s atomic SHM frame slot.
#[derive(Clone, Debug)]
pub struct Frame {
    pub pixels: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
    pub time: f64,
}

/// Read an atomic `GFM1` frame slot written by `gauge-bridge --frame-slot <path>`.
pub fn read_frame_slot(path: &Path) -> Option<(u64, Frame)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 28 || &bytes[0..4] != FRAME_SLOT_MAGIC {
        return None;
    }
    let seq = u64::from_le_bytes(bytes[4..12].try_into().ok()?);
    let width = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
    let height = u32::from_le_bytes(bytes[16..20].try_into().ok()?);
    let time = f64::from_le_bytes(bytes[20..28].try_into().ok()?);
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if bytes.len() < 28 + expected {
        return None;
    }
    let pixels: Arc<[u8]> = Arc::from(&bytes[28..28 + expected]);
    Some((
        seq,
        Frame {
            pixels,
            width,
            height,
            time,
        },
    ))
}

fn allocate_frame_slot_path() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let shm = Path::new("/dev/shm");
    let base = if shm.is_dir() {
        shm.to_path_buf()
    } else {
        std::env::temp_dir()
    };
    base.join(format!("grain-frame-{pid}-{id}.gfm1"))
}

struct Shared {
    closed: AtomicBool,
    latest_frame: Mutex<Option<Frame>>,
    slot_path: PathBuf,
    child: Mutex<Option<Child>>,
}

/// Out-of-process bridge session connected to a `gauge-bridge` subprocess.
pub struct Bridge {
    events_rx: Receiver<Event>,
    events_tx: Outbox,
    commands_tx: SyncSender<Command>,
    shared: Arc<Shared>,
}

impl Bridge {
    /// Open a project by spawning the external `gauge-bridge` engine worker over JSON-lines
    /// stdin/stdout + an atomic RGBA8 frame slot.
    pub fn open(directory: &Path, gauged: &Path) -> Self {
        let (events_tx, events_rx) = wake::outbox(1024);
        let (commands_tx, commands_rx) = mpsc::sync_channel::<Command>(512);
        let slot_path = allocate_frame_slot_path();
        let shared = Arc::new(Shared {
            closed: AtomicBool::new(false),
            latest_frame: Mutex::new(None),
            slot_path: slot_path.clone(),
            child: Mutex::new(None),
        });

        let dir = directory.to_path_buf();
        let gauged_path = gauged.to_path_buf();
        let tx = events_tx.clone();
        let shared_bg = Arc::clone(&shared);

        let _ = thread::Builder::new()
            .name("grain-bridge-wire".into())
            .spawn(move || {
                let _ = tx.send(Event::Connection {
                    status: event::ConnectionStatus::Connecting,
                    message: None,
                });

                let Some(bridge_bin) = grain_paths::find_gauge_bridge(None) else {
                    let _ = tx.send(Event::Connection {
                        status: event::ConnectionStatus::Disconnected,
                        message: Some(
                            "GAUGE engine (`gauge-bridge`) not found. Install GAUGE or set GAUGE_BRIDGE_BIN."
                                .to_owned(),
                        ),
                    });
                    return;
                };

                let mut cmd = ProcCommand::new(&bridge_bin);
                cmd.arg("--dir")
                    .arg(&dir)
                    .arg("--frame-slot")
                    .arg(&slot_path)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                if !gauged_path.as_os_str().is_empty() && gauged_path.is_file() {
                    cmd.arg("--gauged").arg(&gauged_path);
                }

                let mut child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = tx.send(Event::Connection {
                            status: event::ConnectionStatus::Disconnected,
                            message: Some(format!("failed to start gauge-bridge: {e}")),
                        });
                        return;
                    }
                };

                let Some(mut stdin) = child.stdin.take() else {
                    return;
                };
                let Some(stdout) = child.stdout.take() else {
                    return;
                };

                if let Ok(mut guard) = shared_bg.child.lock() {
                    *guard = Some(child);
                }

                // Writer thread: send hello + Commands as JSON lines.
                let shared_writer = Arc::clone(&shared_bg);
                let _ = thread::Builder::new()
                    .name("grain-bridge-writer".into())
                    .spawn(move || {
                        let hello = json!({ "hello": { "wire": WIRE_VERSION } });
                        if writeln!(stdin, "{hello}").is_err() || stdin.flush().is_err() {
                            return;
                        }
                        while let Ok(command) = commands_rx.recv() {
                            if shared_writer.closed.load(Ordering::Relaxed) {
                                break;
                            }
                            let Ok(payload) = serde_json::to_value(&command) else {
                                continue;
                            };
                            let line = json!({ "command": payload });
                            if writeln!(stdin, "{line}").is_err() || stdin.flush().is_err() {
                                break;
                            }
                        }
                    });

                // Reader loop: decode Events and pull atomic RGBA8 frames from slot_path.
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if shared_bg.closed.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(val) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };
                    if val.get("frame").is_some() {
                        if let Some((_, frame)) = read_frame_slot(&slot_path) {
                            if let Ok(mut guard) = shared_bg.latest_frame.lock() {
                                *guard = Some(frame);
                            }
                            tx.ring();
                        }
                        continue;
                    }
                    if let Some(ev_val) = val.get("event")
                        && let Ok(ev) = serde_json::from_value::<Event>(ev_val.clone())
                    {
                        let _ = tx.send(ev);
                    }
                }

                if !shared_bg.closed.load(Ordering::Relaxed) {
                    let _ = tx.send(Event::Connection {
                        status: event::ConnectionStatus::Disconnected,
                        message: Some("gauge-bridge process ended".to_owned()),
                    });
                }
            });

        Self {
            events_rx,
            events_tx,
            commands_tx,
            shared,
        }
    }

    /// Enqueue a command onto the wire to `gauge-bridge`.
    pub fn send(&self, command: Command) -> bool {
        if self.shared.closed.load(Ordering::Relaxed) {
            return false;
        }
        self.commands_tx.try_send(command).is_ok()
    }

    /// Take the next queued event, if any.
    pub fn poll(&self) -> Option<Event> {
        self.events_rx.try_recv().ok()
    }

    /// Take the newest RGBA8 frame received from the atomic SHM frame slot.
    pub fn frame(&self) -> Option<Frame> {
        self.shared
            .latest_frame
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    /// Wake handle signaled whenever events or frames arrive.
    pub fn wake(&self) -> Wake {
        self.events_tx.wake().clone()
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Relaxed);
        if let Ok(mut guard) = self.shared.child.lock()
            && let Some(mut child) = guard.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.shared.slot_path);
        let _ = std::fs::remove_file(self.shared.slot_path.with_extension("tmp"));
    }
}

// ---- Standalone synchronous helpers ------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
    pub repository: &'static str,
}

pub fn about() -> About {
    About {
        name: "GRAIN",
        version: env!("CARGO_PKG_VERSION"),
        license: env!("CARGO_PKG_LICENSE"),
        repository: REPOSITORY,
    }
}

pub fn update_check() -> Result<UpdateCheck, String> {
    grain_cloud::updates::check()
}

pub fn update_check_with_etag(etag: Option<&str>) -> Result<CheckOutcome, String> {
    grain_cloud::updates::check_with_etag(etag)
}

pub fn update_install_kind() -> InstallKind {
    grain_cloud::updates::detect_install_kind()
}

pub fn update_can_self_update(release: &UpdateRelease, install: &InstallKind) -> bool {
    grain_cloud::updates::can_self_update(release, install)
}

pub fn update_download_and_verify(
    release: &UpdateRelease,
    install: &InstallKind,
    on_progress: impl FnMut(DownloadProgress),
) -> Result<DownloadedUpdate, String> {
    grain_cloud::updates::download_and_verify(release, install, on_progress)
}

pub fn update_stage_and_install(
    downloaded: &DownloadedUpdate,
    relaunch_project: Option<&Path>,
) -> Result<(), String> {
    grain_cloud::updates::stage_and_install(downloaded, relaunch_project)
}

pub fn ffmpeg_bin() -> &'static str {
    static BIN: OnceLock<String> = OnceLock::new();
    BIN.get_or_init(|| {
        if let Ok(over) = std::env::var("GAUGE_FFMPEG")
            && !over.trim().is_empty()
        {
            return over;
        }
        if let Some(bridge) = grain_paths::find_gauge_bridge(None)
            && let Ok(out) = ProcCommand::new(&bridge).arg("--ffmpeg-bin").output()
            && out.status.success()
            && let Ok(v) = serde_json::from_slice::<Value>(&out.stdout)
            && let Some(path) = v.get("ffmpeg").and_then(Value::as_str)
        {
            return path.to_owned();
        }
        "ffmpeg".to_owned()
    })
}

pub fn serve_mcp(args: &[String]) -> Option<i32> {
    let (first, rest) = args.split_first()?;
    if first != SERVE_MCP {
        return None;
    }
    let Some(mcp_bin) = grain_paths::find_gauge_mcp(None) else {
        eprintln!("grain {SERVE_MCP}: `gauge-mcp` not found on PATH or GAUGE_MCP_BIN");
        return Some(1);
    };
    let status = ProcCommand::new(mcp_bin)
        .args(rest)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    Some(status.ok().and_then(|s| s.code()).unwrap_or(1))
}

pub fn forward_termination_signals() {
    grain_sidecar::forward_termination_signals();
}

pub fn crash_install() {
    crash::install("grain");
}

pub fn crash_reports() -> CrashReports {
    crash::reports()
}

/// No-op in out-of-process GRAIN (GPU/physics backends live inside the GAUGE engine process).
pub fn init_unified_backends() {}

/// No-op in out-of-process GRAIN (engine drawers live inside `gauge-bridge`).
pub fn drawing_settled(_timeout: Duration) -> bool {
    true
}

/// Best-effort daemon release notification (no-op when out-of-process).
pub fn let_go(_directory: &Path, _timeout: Duration) -> bool {
    true
}

pub fn secret(request: &Value) -> Value {
    secrets::request(request)
}

pub fn secret_get(name: &str) -> Result<Option<String>, String> {
    secrets::get(name)
}

pub fn secret_set(name: &str, value: &str) -> Result<(), String> {
    secrets::set(name, value)
}

pub fn secret_delete(name: &str) -> Result<(), String> {
    secrets::delete(name)
}

pub fn keychain_off() {
    secrets::turn_off();
}

pub fn project_inspect(path: &Path) -> ProjectInfo {
    tasks::inspect_project(path)
}

fn command_context(value: &Value) -> registry::Context {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

pub fn commands_catalog(keymap: &str) -> Value {
    registry::catalog(keymap)
}

pub fn commands_states(context: &Value) -> Value {
    registry::states(&command_context(context))
}

pub fn commands_states_typed(
    context: &CommandContext,
) -> BTreeMap<&'static str, Option<&'static str>> {
    registry::states_typed(context)
}

pub fn commands_resolve_typed(
    id: &str,
    context: &CommandContext,
    params: &Value,
) -> Result<Command, String> {
    registry::run(id, context, params)
}

pub fn commands_run(invocation: &Value) -> Value {
    let id = invocation["command"].as_str().unwrap_or_default();
    let context = command_context(&invocation["context"]);
    match registry::run(id, &context, &invocation["params"]) {
        Ok(request) => json!({"request": request}),
        Err(error) => json!({"error": error}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_slot_roundtrip_is_atomic_and_exact() {
        let dir = tempfile::tempdir().unwrap();
        let slot = dir.path().join("test.gfm1");
        let pixels = vec![255u8, 0, 128, 255, 10, 20, 30, 255];
        let mut raw = Vec::new();
        raw.extend_from_slice(FRAME_SLOT_MAGIC);
        raw.extend_from_slice(&42u64.to_le_bytes());
        raw.extend_from_slice(&2u32.to_le_bytes());
        raw.extend_from_slice(&1u32.to_le_bytes());
        raw.extend_from_slice(&1.25f64.to_le_bytes());
        raw.extend_from_slice(&pixels);
        std::fs::write(&slot, &raw).unwrap();

        let (seq, frame) = read_frame_slot(&slot).expect("valid frame");
        assert_eq!(seq, 42);
        assert_eq!(frame.width, 2);
        assert_eq!(frame.height, 1);
        assert!((frame.time - 1.25).abs() < 1e-12);
        assert_eq!(&*frame.pixels, &pixels[..]);
    }
}
