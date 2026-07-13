mod hooks;
mod mcp;
mod storage;
mod vector;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::env;
use std::path::PathBuf;
use storage::Store;

#[derive(Parser)]
#[command(name = "memory", version, about = "Local, offline memory for AI coding agents")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a .memory/ store in the current project
    Init,
    /// Save a note to memory
    Save {
        text: String,
        /// Tag for where this note came from (e.g. "agent", "git-commit")
        #[arg(long, default_value = "manual")]
        source: String,
    },
    /// Query memory for relevant notes (TF-IDF cosine similarity + recency decay)
    Query {
        text: String,
        #[arg(short, long, default_value_t = 5)]
        limit: usize,
    },
    /// List all stored notes
    List,
    /// Delete notes older than N days
    Prune {
        #[arg(long, default_value_t = 180)]
        older_than_days: i64,
    },
    /// Run as an MCP server (JSON-RPC 2.0 over stdio) for Claude Code / Cursor / etc.
    Serve,
    /// Manage auto-save integrations
    #[command(subcommand)]
    Hook(HookCommand),
}

#[derive(Subcommand)]
enum HookCommand {
    /// Install a git post-commit hook that auto-saves commit messages to memory
    Install,
}

fn project_root() -> Result<PathBuf> {
    Ok(env::current_dir()?)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let root = project_root()?;

    match cli.command {
        Command::Init => {
            Store::init(&root)?;
            println!("Initialized memory store at {}", root.join(".memory").display());
        }
        Command::Save { text, source } => {
            let store = Store::open(&root)?;
            let id = store.save(&text, &source)?;
            println!("Saved note #{id}");
        }
        Command::Query { text, limit } => {
            let store = Store::open(&root)?;
            let results = store.query(&text, limit)?;
            if results.is_empty() {
                println!("No relevant notes found.");
            }
            for note in results {
                println!(
                    "[{:.2}] ({}, {}) {}",
                    note.score, note.source, note.created_at, note.text
                );
            }
        }
        Command::List => {
            let store = Store::open(&root)?;
            for note in store.all()? {
                println!("#{} ({}, {}) {}", note.id, note.source, note.created_at, note.text);
            }
        }
        Command::Prune { older_than_days } => {
            let store = Store::open(&root)?;
            let removed = store.prune(older_than_days)?;
            println!("Removed {removed} note(s) older than {older_than_days} days");
        }
        Command::Serve => {
            let store = Store::open(&root)?;
            mcp::serve(store)?;
        }
        Command::Hook(HookCommand::Install) => {
            hooks::install(&root)?;
        }
    }

    Ok(())
}
