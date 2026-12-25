//! GRAIN unified MCP stdio JSON-RPC server (`grain-mcp`).
//!
//! - On a `.gauge` 4D project with `--proxy-gauge` (or when `gauge-mcp` is available and
//!   4D project mode is requested), proxies directly to `gauge-mcp` (`observe`, `python`, `produce`).
//! - In standalone coding workspace mode, exposes clean MCP tools over `grain_code`
//!   (`workspace_tree`, `read_file`, `search_files`, `run_gpy`).

use grain_code::CodeWorkspace;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut proxy_gauge = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--dir" => {
                if let Some(val) = it.next() {
                    dir = PathBuf::from(val);
                }
            }
            "--proxy-gauge" => proxy_gauge = true,
            _ => {}
        }
    }

    if proxy_gauge {
        let Some(gauge_mcp) = grain_paths::find_gauge_mcp(None) else {
            eprintln!("grain-mcp: `gauge-mcp` not found on PATH or GAUGE_MCP_BIN");
            std::process::exit(1);
        };
        let status = Command::new(gauge_mcp)
            .arg("--dir")
            .arg(&dir)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status();
        std::process::exit(status.ok().and_then(|s| s.code()).unwrap_or(1));
    }

    let mut ws = CodeWorkspace::new(&dir);
    let stdin = BufReader::new(std::io::stdin());
    let mut stdout = std::io::stdout().lock();

    for line in stdin.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        let result = match method {
            "initialize" => json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "grain-mcp",
                    "version": env!("CARGO_PKG_VERSION"),
                }
            }),
            "notifications/initialized" => continue,
            "tools/list" => json!({
                "tools": [
                    {
                        "name": "workspace_tree",
                        "description": "List files and directories inside the active GRAIN workspace.",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "limit": { "type": "integer", "default": 200 } }
                        }
                    },
                    {
                        "name": "read_file",
                        "description": "Read a UTF-8 file relative to the active GRAIN workspace.",
                        "inputSchema": {
                            "type": "object",
                            "required": ["path"],
                            "properties": { "path": { "type": "string" } }
                        }
                    },
                    {
                        "name": "search_files",
                        "description": "Search text across files in the active GRAIN workspace.",
                        "inputSchema": {
                            "type": "object",
                            "required": ["query"],
                            "properties": {
                                "query": { "type": "string" },
                                "limit": { "type": "integer", "default": 50 }
                            }
                        }
                    },
                    {
                        "name": "run_gpy",
                        "description": "Execute a gpy Python script against the active workspace / GAUGE engine.",
                        "inputSchema": {
                            "type": "object",
                            "required": ["script"],
                            "properties": { "script": { "type": "string" } }
                        }
                    }
                ]
            }),
            "tools/call" => handle_tool_call(&mut ws, &params),
            _ => json!({ "error": format!("unsupported method: {method}") }),
        };

        let envelope = json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result,
        });
        if writeln!(stdout, "{envelope}").is_err() || stdout.flush().is_err() {
            break;
        }
    }
}

fn handle_tool_call(ws: &mut CodeWorkspace, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let text = match name {
        "workspace_tree" => {
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
            serde_json::to_string_pretty(&ws.tree(limit)).unwrap_or_default()
        }
        "read_file" => {
            let path = args.get("path").and_then(Value::as_str).unwrap_or("");
            match ws.open_file(Path::new(path)) {
                Ok(buf) => buf.text.clone(),
                Err(e) => format!("error: {e}"),
            }
        }
        "search_files" => {
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
            serde_json::to_string_pretty(&ws.search(query, limit)).unwrap_or_default()
        }
        "run_gpy" => {
            let script = args.get("script").and_then(Value::as_str).unwrap_or("");
            match grain_code::run_gpy_script(ws.root(), Path::new(script)) {
                Ok(out) => serde_json::to_string_pretty(&out).unwrap_or_default(),
                Err(e) => format!("error: {e}"),
            }
        }
        _ => format!("unknown tool: {name}"),
    };
    json!({
        "content": [{ "type": "text", "text": text }]
    })
}
