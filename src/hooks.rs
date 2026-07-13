//! Auto-save integration: a git `post-commit` hook that records each commit
//! message into memory automatically, so an agent's own commits become
//! recallable context without it having to remember to call `memory save`.
//!
//! This is the concrete, shippable version of "auto-save hooks" — MCP tool
//! calls (`memory_save`) already let an agent save proactively mid-session;
//! this hook covers the case where it doesn't.

use anyhow::{Context, Result};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const MARKER: &str = "# installed by agent-memory";

pub fn install(project_root: &Path) -> Result<()> {
    let hooks_dir = project_root.join(".git").join("hooks");
    if !hooks_dir.exists() {
        anyhow::bail!(
            "no .git/hooks directory found at {} — is this a git repo?",
            hooks_dir.display()
        );
    }

    let hook_path = hooks_dir.join("post-commit");
    let memory_bin = std::env::current_exe().context("resolving memory binary path")?;

    let script = format!(
        "#!/bin/sh\n{marker}\nmsg=$(git log -1 --pretty=%B)\n\"{bin}\" save \"$msg\" --source git-commit >/dev/null 2>&1 || true\n",
        marker = MARKER,
        bin = memory_bin.display(),
    );

    if hook_path.exists() {
        let existing = fs::read_to_string(&hook_path).unwrap_or_default();
        if existing.contains(MARKER) {
            println!("post-commit hook already installed at {}", hook_path.display());
            return Ok(());
        }
        anyhow::bail!(
            "{} already exists and wasn't installed by agent-memory — refusing to overwrite",
            hook_path.display()
        );
    }

    fs::write(&hook_path, script)
        .with_context(|| format!("writing {}", hook_path.display()))?;

    #[cfg(unix)]
    {
        let mut perms = fs::metadata(&hook_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&hook_path, perms)?;
    }

    println!("Installed post-commit hook at {}", hook_path.display());
    Ok(())
}
