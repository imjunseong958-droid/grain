//! GRAIN workspace & session daemon (`graind`).
//!
//! Serves lightweight coding workspace JSON-lines RPCs (`tree`, `search`, `status`) on stdio,
//! and delegates `.gauge` 4D project daemon calls directly to `gauged` when `--delegate-gauge`
//! is requested or when launched on a `.gauge` project.

use grain_code::CodeWorkspace;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--delegate-gauge") {
        let Some(gauged) = grain_paths::find_gauged(None) else {
            eprintln!("graind: `gauged` not found on PATH or GAUGED_BIN");
            std::process::exit(1);
        };
        let forwarded: Vec<&String> = args
            .iter()
            .filter(|a| a.as_str() != "--delegate-gauge")
            .collect();
        let status = Command::new(gauged)
            .args(forwarded)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status();
        std::process::exit(status.ok().and_then(|s| s.code()).unwrap_or(1));
    }

    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--dir"
            && let Some(val) = it.next()
        {
            dir = PathBuf::from(val);
        }
    }

    let ws = CodeWorkspace::new(&dir);
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "{}",
        json!({
            "hello": {
                "daemon": "graind",
                "version": env!("CARGO_PKG_VERSION"),
                "workspace": dir,
                "gauge_project": ws.has_gauge_project(),
            }
        })
    );
    let _ = out.flush();

    let reader = BufReader::new(std::io::stdin());
    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(trimmed) {
            Ok(req) => match req.get("op").and_then(Value::as_str) {
                Some("status") => json!({
                    "ok": true,
                    "workspace": ws.root(),
                    "gauge_project": ws.has_gauge_project(),
                    "gauge_bridge": grain_paths::find_gauge_bridge(None),
                }),
                Some("tree") => {
                    let limit = req.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
                    json!({ "ok": true, "entries": ws.tree(limit) })
                }
                Some("search") => {
                    let query = req.get("query").and_then(Value::as_str).unwrap_or("");
                    let limit = req.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
                    json!({ "ok": true, "hits": ws.search(query, limit) })
                }
                other => json!({ "ok": false, "error": format!("unknown op: {other:?}") }),
            },
            Err(e) => json!({ "ok": false, "error": e.to_string() }),
        };
        if writeln!(out, "{response}").is_err() || out.flush().is_err() {
            break;
        }
    }
}
