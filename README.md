# agent-memory

Local, offline, persistent memory for AI coding agents (Claude Code, Cursor, Aider, ...).

Every agent session starts from zero — decisions, conventions, and "why we did
it this way" get lost the moment the chat ends. `agent-memory` is a small
Rust binary that gives agents a durable, per-project memory store: notes get
saved during a session and retrieved by relevance in the next one, entirely
on your machine.

## Status

MVP with all core pieces working:

- **Search** is TF-IDF cosine similarity over the note corpus, computed at
  query time, with a recency-decay factor (30-day half-life) so stale notes
  don't permanently outrank fresh, equally-relevant ones. This is classic
  lexical vector search, not a neural embedding model — it's fully offline
  with zero dependencies and no model download. Swap in a real embedding
  model later if the corpus grows large enough that semantic (not just
  lexical) matching starts to matter.
- **MCP server** (`memory serve`) speaks JSON-RPC 2.0 over stdio with
  `initialize`, `tools/list`, and `tools/call`, exposing `memory_save`,
  `memory_query`, and `memory_list` as tools any MCP-compatible agent host
  can discover and call directly.
- **Auto-save** happens two ways: an agent can call the `memory_save` MCP
  tool proactively mid-session, and `memory hook install` wires a git
  `post-commit` hook that records every commit message automatically —
  so context accumulates even if the agent never calls the tool itself.
- **Note expiry**: `memory prune --older-than-days N` deletes notes past a
  given age; search scoring also decays relevance by age so old notes
  naturally fade before you prune them.

## Usage

```sh
memory init                          # create .memory/ in the current project
memory save "decided not to mock the DB in integration tests"
memory query "database tests"        # TF-IDF + recency-ranked results
memory list                          # dump everything
memory prune --older-than-days 180   # delete notes older than N days
memory serve                         # MCP server (JSON-RPC 2.0) over stdio
memory hook install                  # auto-save git commit messages as notes
```

### Connecting to an MCP-compatible agent

Point your agent host at the binary as a stdio MCP server, e.g. in Claude
Code's MCP config:

```json
{
  "mcpServers": {
    "agent-memory": {
      "command": "/path/to/memory",
      "args": ["serve"]
    }
  }
}
```

## Why local and offline

No API keys, no network calls, no code leaving your machine. Notes live in
a SQLite file at `.memory/memory.db` in your project root.

## Building

Requires a C toolchain (for the bundled SQLite build). On Windows, either
install Visual Studio Build Tools (C++ workload) or build under WSL:

```sh
cargo build --release
```

## Roadmap

- [x] TF-IDF vector search with recency decay (swapped out keyword overlap)
- [x] MCP protocol (JSON-RPC 2.0, tools/list, tools/call)
- [x] Auto-save via MCP tool calls + git post-commit hook
- [x] Note expiry (`memory prune`) and relevance decay for stale decisions
- [ ] Real neural embeddings for semantic (not just lexical) search
- [ ] Hooks for other VCS / editors beyond git post-commit

## License

MIT
