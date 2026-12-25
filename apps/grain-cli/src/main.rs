//! GRAIN product CLI & pluggable agent launcher.
//!
//! - Attaches external coding CLIs (Claude Code, Codex) today via `grain_code::AgentRunner`,
//!   while keeping the backend swappable to a first-party native CLI later (`--agent custom:...`).
//! - Runs `gpy` scripts and workspace queries via `grain_code`.
//! - Delegates 4D engine commands (`render`, `frame`, `posterior`, `worker`, `export`) directly
//!   to the external `gauge` engine binary.

use clap::{Parser, Subcommand};
use grain_code::{AgentRunner, CliAgentBackend, CodeWorkspace};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Parser)]
#[command(
    name = "grain-cli",
    version,
    about = "GRAIN workspace, pluggable coding agent, and GAUGE engine launcher CLI"
)]
struct Cli {
    /// Workspace or project directory (defaults to current working directory).
    #[arg(long, global = true)]
    dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a prompt through a pluggable CLI coding agent (`claude`, `codex`, or custom binary).
    Agent {
        /// Agent backend: `claude-code` (default), `codex`, or an explicit executable path.
        #[arg(long, default_value = "claude-code")]
        backend: String,
        /// Prompt text to pass to the agent.
        #[arg(short, long)]
        prompt: String,
    },
    /// Inspect workspace files (`CodeWorkspace::tree`).
    Tree {
        #[arg(long, default_value_t = 200)]
        limit: usize,
    },
    /// Search workspace text files.
    Search {
        query: String,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Run a `gpy` Python script against the active workspace / GAUGE engine.
    Python { script: PathBuf },
    /// Forward raw arguments directly to the external `gauge` engine binary.
    Engine {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let workspace = cli
        .dir
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    match cli.command {
        None => {
            println!(
                "GRAIN CLI v{} (workspace: {}, gauge project: {})",
                env!("CARGO_PKG_VERSION"),
                workspace.display(),
                workspace.join("project.gauge").is_file()
            );
            Ok(())
        }
        Some(Commands::Agent { backend, prompt }) => {
            let runner = match backend.as_str() {
                "claude" | "claude-code" => CliAgentBackend::ClaudeCode { binary: None },
                "codex" => CliAgentBackend::Codex { binary: None },
                other => CliAgentBackend::Custom {
                    name: other.to_owned(),
                    binary: PathBuf::from(other),
                    args: Vec::new(),
                },
            };
            let out = runner
                .run_prompt(&workspace, &prompt)
                .map_err(anyhow::Error::msg)?;
            print!("{}", out.stdout);
            eprint!("{}", out.stderr);
            std::process::exit(out.exit_code);
        }
        Some(Commands::Tree { limit }) => {
            let ws = CodeWorkspace::new(&workspace);
            let tree = ws.tree(limit);
            println!("{}", serde_json::to_string_pretty(&tree)?);
            Ok(())
        }
        Some(Commands::Search { query, limit }) => {
            let ws = CodeWorkspace::new(&workspace);
            let hits = ws.search(&query, limit);
            println!("{}", serde_json::to_string_pretty(&hits)?);
            Ok(())
        }
        Some(Commands::Python { script }) => {
            let out =
                grain_code::run_gpy_script(&workspace, &script).map_err(anyhow::Error::msg)?;
            print!("{}", out.stdout);
            eprint!("{}", out.stderr);
            std::process::exit(out.exit_code);
        }
        Some(Commands::Engine { args }) => {
            let gauge = grain_paths::find_gauge(None).ok_or_else(|| {
                anyhow::anyhow!("`gauge` engine binary not found on PATH or GAUGE_BIN")
            })?;
            let status = Command::new(gauge)
                .current_dir(&workspace)
                .args(&args)
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()?;
            std::process::exit(status.code().unwrap_or(1));
        }
    }
}
