mod mcp;
mod storage;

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
    },
    /// Query memory for relevant notes
    Query {
        text: String,
        #[arg(short, long, default_value_t = 5)]
        limit: usize,
    },
    /// List all stored notes
    List,
    /// Run as an MCP server over stdio (for Claude Code / Cursor / etc.)
    Serve,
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
        Command::Save { text } => {
            let store = Store::open(&root)?;
            let id = store.save(&text)?;
            println!("Saved note #{id}");
        }
        Command::Query { text, limit } => {
            let store = Store::open(&root)?;
            let results = store.query(&text, limit)?;
            if results.is_empty() {
                println!("No relevant notes found.");
            }
            for note in results {
                println!("[{:.2}] ({}) {}", note.score, note.created_at, note.text);
            }
        }
        Command::List => {
            let store = Store::open(&root)?;
            for note in store.all()? {
                println!("#{} ({}) {}", note.id, note.created_at, note.text);
            }
        }
        Command::Serve => {
            let store = Store::open(&root)?;
            mcp::serve(store)?;
        }
    }

    Ok(())
}
