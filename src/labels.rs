//! Words for people. Raw tool names stay in the model and the log; only views use these.

use ratatui::style::Color;

use crate::theme::Palette;

/// `mcp__server__tool` as its server and tool.
fn mcp(raw: &str) -> Option<(&str, &str)> {
    raw.strip_prefix("mcp__")?.split_once("__")
}

/// The tool without its MCP prefix, as the board knows it.
pub fn short(raw: &str) -> &str {
    mcp(raw).map_or(raw, |m| m.1)
}

fn sentence(name: &str) -> String {
    let words = name.replace(['_', '-'], " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().chain(chars).collect::<String>()
    })
}

pub fn tool(raw: &str) -> String {
    if let Some((server, name)) = mcp(raw) {
        return match name {
            "list_board" => "Board · View tasks".into(),
            "publish_notice" | "add_task" | "claim_task" | "release_task" | "complete_task" => {
                format!("Board · {}", sentence(name))
            }
            _ => format!("{} · {}", sentence(server), sentence(name)),
        };
    }
    match raw {
        "Read" => "Read file",
        "Edit" | "MultiEdit" | "NotebookEdit" | "apply_patch" => "Edit file",
        "Write" => "Write file",
        "Bash" | "shell" | "exec_command" => "Run command",
        "Grep" => "Search",
        "Glob" => "Find files",
        "WebFetch" => "Fetch page",
        "WebSearch" => "Search web",
        "Agent" | "Task" => "Delegate",
        "TodoWrite" => "Plan",
        "ToolSearch" => "Find tools",
        other => other,
    }
    .into()
}

/// One colour per kind of tool, the same in every chart.
pub fn tool_ink(label: &str, p: Palette) -> Color {
    match label {
        l if l.starts_with("Board") => p.waiting,
        "Read file" | "Search" | "Find files" | "Fetch page" | "Search web" => p.info,
        "Edit file" | "Write file" => p.accent,
        "Run command" => p.working,
        _ => p.muted,
    }
}

/// A small mark for the provider, beside its name.
pub fn provider_mark(provider: &str) -> &'static str {
    match provider {
        "claude-code" => "✻",
        "codex" => "◎",
        "hermes" => "◈",
        _ => "◇",
    }
}

pub fn provider(name: &str) -> String {
    match name {
        "claude-code" => "Claude Code".into(),
        other => sentence(other),
    }
}
