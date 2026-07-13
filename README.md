# agent-memory

Local, offline, persistent memory for AI coding agents (Claude Code, Cursor, Aider, ...).

Every agent session starts from zero — decisions, conventions, and "why we did
it this way" get lost the moment the chat ends. `agent-memory` is a small
Rust binary that gives agents a durable, per-project memory store: notes get
saved during a session and retrieved by relevance in the next one, entirely
on your machine.

## Status

Early MVP. Search is currently keyword-overlap, not embeddings — good enough
for a few hundred notes, with vector search planned once the core is proven
out. The `serve` command speaks a minimal JSON-line protocol as a stand-in
for full MCP (JSON-RPC 2.0 + tools/list + tools/call) — swap it in once the
storage layer is stable.

## Usage

```sh
memory init                       # create .memory/ in the current project
memory save "decided not to mock the DB in integration tests"
memory query "database tests"     # returns relevant notes, most relevant first
memory list                       # dump everything
memory serve                      # stdio JSON-line server for agent integration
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

- [ ] Real embedding-based search (swap keyword overlap once corpus grows)
- [ ] Full MCP protocol (JSON-RPC 2.0, tools/list, tools/call)
- [ ] Agent auto-save hooks (agent writes facts as it works, not just on request)
- [ ] Note expiry / relevance decay for stale decisions

## License

MIT
