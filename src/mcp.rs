//! Minimal MCP server: JSON-RPC 2.0 over stdio.
//!
//! Implements the subset of the Model Context Protocol that agent hosts
//! (Claude Code, Cursor, etc.) need to discover and call tools:
//! `initialize`, `tools/list`, and `tools/call`. Notifications (requests
//! without an `id`) are accepted and produce no response, per spec.

use crate::storage::Store;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const PROTOCOL_VERSION: &str = "2024-11-05";
const SERVER_NAME: &str = "agent-memory";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Deserialize)]
struct RpcRequest {
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Serialize)]
struct RpcError {
    code: i32,
    message: String,
}

pub fn serve(store: Store) -> Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        let request: RpcRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                write_response(
                    &mut out,
                    RpcResponse {
                        jsonrpc: "2.0",
                        id: Value::Null,
                        result: None,
                        error: Some(RpcError {
                            code: -32700,
                            message: format!("parse error: {e}"),
                        }),
                    },
                )?;
                continue;
            }
        };

        // Notifications (no id) get no response, per JSON-RPC 2.0.
        let Some(id) = request.id.clone() else {
            continue;
        };

        let response = match handle(&store, &request.method, &request.params) {
            Ok(result) => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(result),
                error: None,
            },
            Err(e) => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(RpcError {
                    code: -32000,
                    message: e.to_string(),
                }),
            },
        };

        write_response(&mut out, response)?;
    }

    Ok(())
}

fn write_response(out: &mut impl Write, response: RpcResponse) -> Result<()> {
    writeln!(out, "{}", serde_json::to_string(&response)?)?;
    out.flush()?;
    Ok(())
}

fn handle(store: &Store, method: &str, params: &Value) -> Result<Value> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION },
            "capabilities": { "tools": {} }
        })),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => handle_tool_call(store, params),
        other => anyhow::bail!("unknown method: {other}"),
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "memory_save",
            "description": "Save a fact, decision, or piece of project context to persistent memory so future sessions can recall it.",
            "inputSchema": {
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }
        },
        {
            "name": "memory_query",
            "description": "Retrieve previously saved facts relevant to a topic or task.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string" },
                    "limit": { "type": "integer" }
                },
                "required": ["text"]
            }
        },
        {
            "name": "memory_list",
            "description": "List all facts currently stored in memory.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

fn handle_tool_call(store: &Store, params: &Value) -> Result<Value> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("missing tool name"))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));

    let content = match name {
        "memory_save" => {
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing 'text' argument"))?;
            let id = store.save(text, "agent")?;
            json!({ "id": id })
        }
        "memory_query" => {
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing 'text' argument"))?;
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(5) as usize;
            serde_json::to_value(store.query(text, limit)?)?
        }
        "memory_list" => serde_json::to_value(store.all()?)?,
        other => anyhow::bail!("unknown tool: {other}"),
    };

    Ok(json!({
        "content": [{ "type": "text", "text": content.to_string() }]
    }))
}
