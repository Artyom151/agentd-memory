//! Minimal stdio JSON-line server.
//!
//! This is a starting point, not a full MCP protocol implementation.
//! Real MCP uses JSON-RPC 2.0 over stdio with an initialize handshake and
//! a `tools/list` + `tools/call` surface — swap this loop for that once
//! the core memory logic is proven out.

use crate::storage::Store;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Write};

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
enum Request {
    Save { text: String },
    Query { text: String, limit: Option<usize> },
}

#[derive(Serialize)]
struct Response {
    ok: bool,
    result: serde_json::Value,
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

        let response = match serde_json::from_str::<Request>(&line) {
            Ok(Request::Save { text }) => match store.save(&text) {
                Ok(id) => Response {
                    ok: true,
                    result: serde_json::json!({ "id": id }),
                },
                Err(e) => error_response(e),
            },
            Ok(Request::Query { text, limit }) => {
                match store.query(&text, limit.unwrap_or(5)) {
                    Ok(notes) => Response {
                        ok: true,
                        result: serde_json::to_value(notes)?,
                    },
                    Err(e) => error_response(e),
                }
            }
            Err(e) => error_response(anyhow::anyhow!(e)),
        };

        writeln!(out, "{}", serde_json::to_string(&response)?)?;
        out.flush()?;
    }

    Ok(())
}

fn error_response(e: anyhow::Error) -> Response {
    Response {
        ok: false,
        result: serde_json::json!({ "error": e.to_string() }),
    }
}
