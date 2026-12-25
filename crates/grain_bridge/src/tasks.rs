//! Offline-capable project inspection and out-of-process `gauge-bridge --task` runner.

use grain_protocol::{CreatedProject, GitTools};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcCommand, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PROJECT_FILE: &str = "project.gauge";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub path: PathBuf,
    pub exists: bool,
    pub project: bool,
    pub name: String,
    pub repository: bool,
    pub branch: Option<String>,
    pub remote: Option<String>,
    pub modified: Option<String>,
    pub presets: usize,
}

#[derive(Clone, Debug)]
pub enum TaskStatus {
    Running { message: Option<String> },
    Done(TaskDone),
    Failed { error: String },
}

#[derive(Clone, Debug)]
pub enum TaskDone {
    Project(CreatedProject),
    Tools(GitTools),
}

/// Asynchronous launcher task executed by `gauge-bridge --task <json>` (or locally for `tools`).
pub struct Task {
    status: Arc<Mutex<TaskStatus>>,
}

impl Task {
    pub fn start(request: Value) -> Self {
        let status = Arc::new(Mutex::new(TaskStatus::Running { message: None }));
        let slot = Arc::clone(&status);
        let _ = thread::Builder::new()
            .name("grain-task".into())
            .spawn(move || {
                run_task(request, &slot);
            });
        Self { status }
    }

    pub fn status(&self) -> TaskStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| TaskStatus::Failed {
                error: "task lock poisoned".into(),
            })
    }
}

fn set_status(slot: &Arc<Mutex<TaskStatus>>, next: TaskStatus) {
    if let Ok(mut guard) = slot.lock() {
        *guard = next;
    }
}

fn run_task(request: Value, slot: &Arc<Mutex<TaskStatus>>) {
    if request.get("type").and_then(Value::as_str) == Some("tools") {
        let git = ProcCommand::new("git")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        let gh = ProcCommand::new("gh")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        set_status(
            slot,
            TaskStatus::Done(TaskDone::Tools(GitTools {
                git,
                gh,
                gh_user: None,
            })),
        );
        return;
    }

    let Some(bridge_bin) = grain_paths::find_gauge_bridge(None) else {
        set_status(
            slot,
            TaskStatus::Failed {
                error: "GAUGE engine (`gauge-bridge`) was not found on PATH or GAUGE_BRIDGE_BIN"
                    .into(),
            },
        );
        return;
    };

    let Ok(payload) = serde_json::to_string(&request) else {
        set_status(
            slot,
            TaskStatus::Failed {
                error: "invalid task JSON".into(),
            },
        );
        return;
    };

    let mut child = match ProcCommand::new(&bridge_bin)
        .args(["--task", &payload])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            set_status(
                slot,
                TaskStatus::Failed {
                    error: format!("failed to launch gauge-bridge: {e}"),
                },
            );
            return;
        }
    };

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match v.get("status").and_then(Value::as_str) {
                Some("running") => {
                    let message = v
                        .get("message")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned);
                    set_status(slot, TaskStatus::Running { message });
                }
                Some("done") => match v.get("kind").and_then(Value::as_str) {
                    Some("project") => {
                        let path = v
                            .get("path")
                            .and_then(Value::as_str)
                            .map(PathBuf::from)
                            .unwrap_or_default();
                        let remote = v
                            .get("remote")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned);
                        let warnings = v
                            .get("warnings")
                            .and_then(Value::as_array)
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                                    .collect()
                            })
                            .unwrap_or_default();
                        set_status(
                            slot,
                            TaskStatus::Done(TaskDone::Project(CreatedProject {
                                path,
                                remote,
                                warnings,
                            })),
                        );
                        let _ = child.wait();
                        return;
                    }
                    Some("tools") => {
                        let git = v.get("git").and_then(Value::as_bool).unwrap_or(false);
                        let gh = v.get("gh").and_then(Value::as_bool).unwrap_or(false);
                        let gh_user = v
                            .get("gh_user")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned);
                        set_status(
                            slot,
                            TaskStatus::Done(TaskDone::Tools(GitTools { git, gh, gh_user })),
                        );
                        let _ = child.wait();
                        return;
                    }
                    _ => {}
                },
                Some("failed") => {
                    let error = v
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("task failed")
                        .to_owned();
                    set_status(slot, TaskStatus::Failed { error });
                    let _ = child.wait();
                    return;
                }
                _ => {}
            }
        }
    }
    let _ = child.wait();
}

/// Offline-capable local project inspection (works even when `gauge-bridge` is not installed).
pub fn inspect_project(directory: &Path) -> ProjectInfo {
    if directory.as_os_str().to_string_lossy().trim().is_empty() {
        return ProjectInfo {
            path: directory.to_path_buf(),
            ..ProjectInfo::default()
        };
    }
    let document = directory.join(PROJECT_FILE);
    let exists = directory.is_dir();
    let folder = directory
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| directory.to_string_lossy().into_owned());
    let name = fs::read_to_string(&document)
        .ok()
        .and_then(|text| document_name(&text))
        .unwrap_or(folder);
    let repository = exists && directory.join(".git").exists();
    let (branch, remote) = if repository {
        (
            git_text(directory, &["rev-parse", "--abbrev-ref", "HEAD"]),
            git_text(directory, &["remote", "get-url", "origin"]),
        )
    } else {
        (None, None)
    };
    let modified = fs::metadata(&document)
        .and_then(|m| m.modified())
        .ok()
        .map(iso8601);
    let presets = fs::read_dir(directory.join("presets"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext == "gpreset")
                })
                .count()
        })
        .unwrap_or(0);
    ProjectInfo {
        path: directory.to_path_buf(),
        exists,
        project: document.is_file(),
        name,
        repository,
        branch,
        remote,
        modified,
        presets,
    }
}

fn git_text(dir: &Path, args: &[&str]) -> Option<String> {
    let out = ProcCommand::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn document_name(text: &str) -> Option<String> {
    let line = text
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with("project "))?;
    let start = line.find(" name=\"")? + " name=\"".len();
    let mut name = String::new();
    let mut chars = line[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(name),
            '\\' => match chars.next()? {
                'n' => name.push('\n'),
                't' => name.push('\t'),
                other => name.push(other),
            },
            c => name.push(c),
        }
    }
    None
}

fn iso8601(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (hour, rest) = (rest / 3_600, rest % 3_600);
    let (minute, second) = (rest / 60, rest % 60);
    // Howard Hinnant's civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}
