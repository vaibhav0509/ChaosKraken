//! `swarm mcp`: the board as an MCP server over stdio (JSON-RPC, one message a line).

use std::io::{BufRead, Write};
use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use crate::board;

fn tools() -> Value {
    let tool = |name: &str, about: &str, fields: &[&str]| {
        let properties: serde_json::Map<String, Value> = fields
            .iter()
            .map(|f| {
                let kind = if *f == "task_id" { "integer" } else { "string" };
                (f.to_string(), json!({"type": kind}))
            })
            .collect();
        json!({"name": name, "description": about,
               "inputSchema": {"type": "object", "properties": properties, "required": fields}})
    };
    json!([
        tool(
            "list_board",
            "Read the shared notices and tasks of this project.",
            &[]
        ),
        tool(
            "publish_notice",
            "Tell the other agents something. `agent` is your name.",
            &["agent", "text"]
        ),
        tool(
            "add_task",
            "Put a task on the shared board.",
            &["agent", "text"]
        ),
        tool(
            "claim_task",
            "Claim a task before working on it. Fails if taken.",
            &["agent", "task_id"]
        ),
        tool(
            "complete_task",
            "Mark your claimed task done.",
            &["agent", "task_id"]
        ),
    ])
}

/// The reply to one message; `None` for notifications, which get none.
pub fn handle(board_path: &Path, message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let params = &message["params"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "swarm-board", "version": env!("CARGO_PKG_VERSION")},
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let (text, failed) = match board::call(board_path, name, &params["arguments"]) {
                Ok(text) => (text, false),
                Err(e) => (format!("{e:#}"), true),
            };
            json!({"content": [{"type": "text", "text": text}], "isError": failed})
        }
        _ => {
            return Some(json!({"jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": "method not found"}}));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

pub fn serve(board_path: &Path) -> Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let reply = match serde_json::from_str::<Value>(&line?) {
            Ok(message) => handle(board_path, &message),
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null,
                "error": {"code": -32700, "message": "parse error"}})),
        };
        if let Some(reply) = reply {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}
