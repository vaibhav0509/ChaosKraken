//! Event protocol v1 (docs/ARCHITECTURE.md): metadata only, and only for sessions under one folder.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pixtuoid_core::{AgentEvent, AgentId, Transport};
use serde_json::{Value, json};

const MAX_LOG_BYTES: u64 = 10 * 1024 * 1024;

struct Agent {
    provider: String,
    session: String,
    tool: Option<String>,
    /// Where it works and who spawned it, kept so a replay can rebuild the scene.
    folder: PathBuf,
    parent: Option<AgentId>,
}

/// The sessions inside `root`. Everything else is invisible to the screen and the log.
pub struct Scope {
    root: PathBuf,
    agents: HashMap<AgentId, Agent>,
}

impl Scope {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            agents: HashMap::new(),
        }
    }

    /// Whether `event` belongs to an in-scope agent; learns agents from their start events.
    pub fn admit(&mut self, event: &AgentEvent) -> bool {
        let (source, session_id, cwd) = match event {
            AgentEvent::SessionStart {
                source,
                session_id,
                cwd,
                ..
            } => (source, session_id, Some(cwd)),
            AgentEvent::Identity {
                source,
                session_id,
                cwd,
                ..
            } => (source, session_id, cwd.as_ref()),
            other => return self.agents.contains_key(&other.agent_id()),
        };
        // `..` would pass a component-wise prefix check, so refuse it.
        let inside = cwd.is_some_and(|c| {
            c.starts_with(&self.root) && !c.components().any(|p| p.as_os_str() == "..")
        });
        if inside {
            self.agents
                .entry(event.agent_id())
                .or_insert_with(|| Agent {
                    provider: source.clone(),
                    session: session_id.clone(),
                    tool: None,
                    folder: cwd.cloned().unwrap_or_default(),
                    parent: match event {
                        AgentEvent::SessionStart { parent_id, .. } => *parent_id,
                        _ => None,
                    },
                });
        }
        self.agents.contains_key(&event.agent_id())
    }

    /// The log line for an admitted event, `None` for types v1 does not keep.
    /// Never copies `detail`, `reason` or labels: they can hold commands and prompts.
    pub fn record(
        &mut self,
        event: &AgentEvent,
        transport: Transport,
        ts: SystemTime,
    ) -> Option<Value> {
        let id = event.agent_id();
        let agent = self.agents.get_mut(&id)?;
        if let AgentEvent::ToolUsePending { tool_name, .. } = event {
            agent.tool = tool_name.clone();
        }
        let mut extra = None;
        let kind = match event {
            AgentEvent::SessionStart {
                parent_id: None, ..
            } => "session.started",
            AgentEvent::SessionStart { .. } => "agent.spawned",
            AgentEvent::SessionEnd { .. } => "session.ended",
            AgentEvent::ToolUseStart { .. } => {
                extra = agent.tool.take().map(|t| ("tool", json!(t)));
                "tool.started"
            }
            AgentEvent::ToolUseEnd { .. } => "tool.completed",
            AgentEvent::TurnStart { .. } => "turn.started",
            AgentEvent::TurnEnd { .. } => "turn.ended",
            AgentEvent::UserActionRequest { .. } => "approval.requested",
            AgentEvent::UserActionResolved { .. } => "approval.resolved",
            AgentEvent::Usage { fresh_tokens, .. } => {
                extra = Some(("fresh_tokens", json!(fresh_tokens)));
                "usage.tokens"
            }
            _ => return None,
        };
        let mut line = json!({
            "v": 1,
            "ts": ts.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
            "root": self.root,
            "folder": agent.folder,
            "provider": agent.provider,
            "session": agent.session,
            "agent": id.raw().to_string(),
            "type": kind,
            "provenance": "observed",
            "transport": format!("{transport:?}").to_lowercase(),
        });
        if let Some(parent) = agent.parent {
            line["parent"] = json!(parent.raw().to_string());
        }
        if let Some((key, value)) = extra {
            line[key] = value;
        }
        Some(line)
    }
}

/// The event log. Of several windows on one folder only one writes; when it closes,
/// the next event finds the lock free and another takes over.
pub struct Log {
    path: PathBuf,
    turn: File,
}

impl Log {
    pub fn open(state: &Path, root: &Path) -> io::Result<Self> {
        let name = root.to_string_lossy().replace('/', "_");
        let turn = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(state.join(format!("events{name}.lock")))?;
        Ok(Self {
            path: state.join("events.jsonl"),
            turn,
        })
    }

    pub fn write(&self, line: &Value) -> io::Result<()> {
        match self.turn.try_lock() {
            Ok(()) => append(&self.path, line),
            Err(TryLockError::WouldBlock) => Ok(()),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }
}

/// The log and the older file before it, oldest first.
pub fn read(state: &Path) -> String {
    ["events.jsonl.1", "events.jsonl"]
        .iter()
        .filter_map(|f| fs::read_to_string(state.join(f)).ok())
        .collect()
}

/// Appends one JSON line to an owner-only file, keeping one older file past the size cap.
fn append(path: &Path, line: &Value) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|m| m.len() >= MAX_LOG_BYTES) {
        fs::rename(path, path.with_extension("jsonl.1"))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(format!("{line}\n").as_bytes())
}
