//! Lightweight panic / crash report recorder for GRAIN (stored under `~/.grain/crashes`).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashReport {
    pub path: PathBuf,
    pub component: String,
    pub at_ms: u128,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrashReports {
    pub folder: Option<PathBuf>,
    pub reports: Vec<CrashReport>,
}

pub fn install(component: &'static str) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = folder() {
            let _ = fs::create_dir_all(&dir);
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            let file = dir.join(format!("{component}-{ms}.log"));
            let body = format!("component: {component}\nat_ms: {ms}\npanic: {info}\n");
            let _ = fs::write(&file, body);
        }
        prev(info);
    }));
}

pub fn folder() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("GRAIN_CRASH_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(value));
    }
    grain_paths::crash_dir()
}

pub fn reports() -> CrashReports {
    let dir = folder();
    let list = dir.as_deref().map(read_reports).unwrap_or_default();
    CrashReports {
        folder: dir,
        reports: list,
    }
}

fn read_reports(dir: &Path) -> Vec<CrashReport> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Ok(body) = fs::read_to_string(&path) else {
            continue;
        };
        let component = body
            .lines()
            .find_map(|l| l.strip_prefix("component:"))
            .map(str::trim)
            .unwrap_or("grain")
            .to_owned();
        let at_ms = body
            .lines()
            .find_map(|l| l.strip_prefix("at_ms:"))
            .and_then(|s| s.trim().parse::<u128>().ok())
            .or_else(|| {
                fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis())
            })
            .unwrap_or(0);
        let message = body
            .lines()
            .find_map(|l| l.strip_prefix("panic:"))
            .map(str::trim)
            .unwrap_or_else(|| body.lines().next().unwrap_or(""))
            .to_owned();
        out.push(CrashReport {
            path,
            component,
            at_ms,
            message,
        });
    }
    out.sort_by(|a, b| b.at_ms.cmp(&a.at_ms));
    out
}
