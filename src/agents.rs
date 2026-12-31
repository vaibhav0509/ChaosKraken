//! The programs a desk can run: two built in, and any others from the user's own file.
//!
//! That file is the only one read. One inside a project is not, since a cloned repository
//! could then choose what runs here.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

use crate::model::clean;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    /// Takes `--session-id`, so its hooks can be told apart from the start.
    pub takes_id: bool,
}

/// What the launcher offers, and why the user's file could not be used, if so.
#[derive(Debug, Default)]
pub struct Launcher {
    pub programs: Vec<Program>,
    pub picked: usize,
    pub problem: Option<String>,
}

fn built_in() -> Vec<Program> {
    [
        ("Claude Code", "claude", true),
        ("Codex CLI", "codex", false),
    ]
    .map(|(name, command, takes_id)| Program {
        name: name.into(),
        command: command.into(),
        args: Vec::new(),
        takes_id,
    })
    .into()
}

/// `$XDG_CONFIG_HOME/swarm/agents.json`, default `~/.config/swarm/agents.json`.
fn file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("swarm/agents.json"))
}

/// Read each time the launcher opens, so an edit needs no restart.
pub fn launcher(picked: usize) -> Launcher {
    let more = match file().map(|f| (std::fs::read_to_string(&f), f)) {
        Some((Ok(text), f)) => parse(&text).with_context(|| f.display().to_string()),
        Some((Err(e), f)) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| f.display().to_string())
        }
        _ => Ok(Vec::new()),
    };
    let mut programs = built_in();
    let problem = match more {
        Ok(more) => {
            programs.extend(more);
            None
        }
        Err(e) => Some(format!("{e:#}")),
    };
    let picked = picked.min(programs.len() - 1);
    Launcher {
        programs,
        picked,
        problem,
    }
}

/// `[{"name": "My Agent", "command": "my-agent", "args": []}]`
pub fn parse(text: &str) -> Result<Vec<Program>> {
    let list: Value = serde_json::from_str(text)?;
    let list = list.as_array().context("expected a list of agents")?;
    let mut all = built_in();
    for (i, item) in list.iter().enumerate() {
        let field = |key: &str| {
            let text = item[key].as_str().map(str::trim).unwrap_or_default();
            ensure!(!text.is_empty(), "agent {}: `{key}` is missing", i + 1);
            Ok(text.to_string())
        };
        let (name, command) = (clean(&field("name")?), field("command")?);
        ensure!(
            all.iter().all(|p| p.name != name),
            "`{name}` is there twice"
        );
        // A relative path would mean another program in every project.
        ensure!(
            !command.contains('/') || Path::new(&command).is_absolute(),
            "{name}: `command` must be a plain name or a full path"
        );
        let args = match &item["args"] {
            Value::Null => Vec::new(),
            Value::Array(args) => args
                .iter()
                .map(|a| a.as_str().map(String::from))
                .collect::<Option<_>>()
                .with_context(|| format!("{name}: `args` must be text"))?,
            _ => bail!("{name}: `args` must be a list"),
        };
        all.push(Program {
            name,
            command,
            args,
            takes_id: false,
        });
    }
    Ok(all.split_off(built_in().len()))
}

impl Program {
    /// Looks, and runs nothing.
    pub fn installed(&self) -> bool {
        let runs = |p: &Path| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        };
        let command = Path::new(&self.command);
        command.is_absolute() && runs(command)
            || std::env::var_os("PATH")
                .is_some_and(|path| std::env::split_paths(&path).any(|d| runs(&d.join(command))))
    }
}
