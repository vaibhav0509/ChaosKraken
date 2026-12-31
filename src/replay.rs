//! A timeline of recorded (or scripted) lines, played through `Model`. Nothing is executed.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use pixtuoid_core::{AgentEvent, AgentId};
use serde_json::{Value, json};

use crate::board;
use crate::model::{Model, Person};

/// Quiet stretches are cut to this.
const MAX_GAP_MS: u64 = 3_000;
/// shortcut: the newest lines only, every one is read each frame; index them to go further back.
const MAX_LINES: usize = 5_000;
pub const SPEEDS: [f64; 5] = [0.5, 1.0, 2.0, 4.0, 8.0];

pub type Timeline = Vec<(Duration, Value)>;

/// This folder's log lines and board actions in order, quiet stretches cut.
/// Unreadable lines are skipped.
pub fn load(log: &str, root: &str, board: &Value) -> Timeline {
    let mut lines: Vec<(u64, Value)> = log
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| inside(line, root) && plays(line))
        .filter_map(|line| Some((line["ts"].as_u64()?, line)))
        .collect();
    one_recorder(&mut lines);
    lines.sort_by_key(|l| l.0);
    lines.drain(..lines.len().saturating_sub(MAX_LINES));
    add_starts(&mut lines);
    let Some(first) = lines.iter().map(|l| l.0).min() else {
        return Vec::new();
    };
    lines.extend(board_lines(board).map(|(ts, line)| (ts.max(first), line)));
    lines.sort_by_key(|l| l.0);
    let (mut at, mut last) = (0, first);
    lines
        .into_iter()
        .map(|(ts, line)| {
            at += ts.saturating_sub(last).min(MAX_GAP_MS);
            last = ts;
            (Duration::from_millis(at), line)
        })
        .collect()
}

fn inside(line: &Value, root: &str) -> bool {
    line["folder"]
        .as_str()
        .is_some_and(|f| Path::new(f).starts_with(root))
}

/// The folders the agents in `root` worked in: where their boards are.
pub fn folders(log: &str, root: &str) -> HashSet<PathBuf> {
    log.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| inside(line, root))
        .filter_map(|line| line["folder"].as_str().map(PathBuf::from))
        .collect()
}

/// Two windows with different scopes both record an agent: keep the fuller account of each.
fn one_recorder(lines: &mut Vec<(u64, Value)>) {
    let mut counts: HashMap<(String, String), usize> = HashMap::new();
    let key = |l: &Value| (l["agent"].to_string(), l["root"].to_string());
    for (_, line) in lines.iter() {
        *counts.entry(key(line)).or_default() += 1;
    }
    let mut best: HashMap<String, (usize, String)> = HashMap::new();
    for ((agent, root), n) in counts {
        let kept = best.entry(agent).or_default();
        *kept = kept.clone().max((n, root));
    }
    lines.retain(|(_, line)| {
        let (agent, root) = key(line);
        best[&agent].1 == root
    });
}

/// An agent already at work when recording began has no start line: give it one.
fn add_starts(lines: &mut Vec<(u64, Value)>) {
    let mut seen = HashSet::new();
    let mut starts = Vec::new();
    for (ts, line) in lines.iter() {
        let kind = line["type"].as_str().unwrap_or_default();
        if seen.insert(line["agent"].to_string())
            && !matches!(kind, "session.started" | "agent.spawned")
        {
            let mut start = line.clone();
            start["type"] = json!(if line["parent"].is_string() {
                "agent.spawned"
            } else {
                "session.started"
            });
            starts.push((*ts, start));
        }
    }
    // The sort is stable: a start stays ahead of the line it was made from.
    lines.splice(0..0, starts);
    lines.sort_by_key(|l| l.0);
}

/// The board file's own timestamps, turned back into the actions that made it.
fn board_lines(shared: &Value) -> impl Iterator<Item = (u64, Value)> {
    let line = |at: &Value, tool: &str, args: Value| {
        (
            board::millis(board::time(at)),
            json!({"type": format!("board.{tool}"), "args": args}),
        )
    };
    let mut out = Vec::new();
    for n in shared["notices"].as_array().into_iter().flatten() {
        let args = json!({"agent": n["by"], "text": n["text"]});
        out.push(line(&n["at"], "publish_notice", args));
    }
    for t in shared["tasks"].as_array().into_iter().flatten() {
        // `after` is left out: a task it names may be gone, and what was claimed was allowed.
        let (ts, mut added) = line(
            &t["at"],
            "add_task",
            json!({"agent": t["added_by"], "text": t["title"]}),
        );
        added["id"] = t["id"].clone();
        out.push((ts, added));
        if t["owner"].is_string() {
            let args = json!({"agent": t["owner"], "task_id": t["id"]});
            out.push(line(&t["claimed_at"], "claim_task", args.clone()));
            if t["done"] == true {
                out.push(line(&t["done_at"], "complete_task", args));
            }
        }
    }
    out.into_iter()
}

/// Whether a log line means anything to a replay.
fn plays(line: &Value) -> bool {
    event(line).is_some() || (line["type"] == "input.requested" && agent(line).is_some())
}

pub fn agent(line: &Value) -> Option<AgentId> {
    let id: u64 = line["agent"].as_str()?.parse().ok()?;
    serde_json::from_value(json!(id)).ok()
}

pub fn event(line: &Value) -> Option<AgentEvent> {
    let id: u64 = line["agent"].as_str()?.parse().ok()?;
    let (name, mut body) = match line["type"].as_str()? {
        "session.started" | "agent.spawned" => (
            "SessionStart",
            json!({"source": line["provider"], "session_id": line["session"], "cwd": line["folder"],
                   "parent_id": line["parent"].as_str().and_then(|p| p.parse::<u64>().ok())}),
        ),
        "session.ended" => ("SessionEnd", json!({"as_child": false})),
        "tool.started" => (
            "ToolUseStart",
            json!({"tool_use_id": null,
                   "detail": {"Generic": {"display": line["tool"].as_str().unwrap_or("tool")}}}),
        ),
        "tool.completed" => ("ToolUseEnd", json!({"tool_use_id": null})),
        "turn.started" => (
            "TurnStart",
            json!({"turn": {"Seq": line["ts"].as_u64().unwrap_or(1)}}),
        ),
        "turn.ended" => ("TurnEnd", json!({})),
        // The log keeps no call ids: a made-up one ties an answer to its request.
        "approval.requested" => ("UserActionRequest", json!({"tool_use_id": "asked"})),
        "approval.resolved" => ("UserActionResolved", json!({"by": {"Approved": "asked"}})),
        _ => return None,
    };
    body["agent_id"] = json!(id);
    serde_json::from_value(json!({ name: body })).ok()
}

/// What a timeline mark stands for, in legend order.
pub const MARKS: [(char, &str); 5] = [
    ('+', "added"),
    ('◆', "claimed"),
    ('✓', "done"),
    ('●', "notice"),
    ('!', "approval"),
];

/// One person's part in the whole timeline.
pub struct Track {
    pub person: Person,
    pub from: Duration,
    pub to: Duration,
    /// When a call opened or closed.
    pub calls: Vec<(Duration, bool)>,
}

/// The whole timeline seen once, so tracks and names need no second look.
#[derive(Default)]
pub struct Cast {
    pub tracks: Vec<Track>,
    pub marks: Vec<(Duration, char)>,
    /// Moments worth jumping to.
    stops: Vec<Duration>,
}

pub fn opens(kind: &str) -> Option<bool> {
    match kind {
        "tool.started" => Some(true),
        "tool.completed" | "turn.ended" | "session.ended" | "approval.requested"
        | "input.requested" => Some(false),
        _ => None,
    }
}

impl Cast {
    /// `end` is the model after the last line.
    fn new(lines: &[(Duration, Value)], end: &Model, total: Duration) -> Self {
        let mut calls: HashMap<AgentId, Vec<(Duration, bool)>> = HashMap::new();
        let mut cast = Self::default();
        for (at, line) in lines {
            let kind = line["type"].as_str().unwrap_or_default();
            if let (Some(id), Some(on)) = (agent(line), opens(kind)) {
                calls.entry(id).or_default().push((*at, on));
            }
            let mark = match kind {
                "board.add_task" => Some('+'),
                "board.claim_task" => Some('◆'),
                "board.complete_task" => Some('✓'),
                "board.publish_notice" => Some('●'),
                "approval.requested" => Some('!'),
                _ => None,
            };
            cast.marks.extend(mark.map(|m| (*at, m)));
            if mark.is_some()
                || matches!(kind, "session.started" | "agent.spawned" | "session.ended")
            {
                cast.stops.push(*at);
            }
        }
        cast.stops.dedup();
        let since = |t: SystemTime| t.duration_since(end.started).unwrap_or_default();
        cast.tracks = end
            .people
            .iter()
            .map(|p| Track {
                person: p.clone(),
                from: since(p.joined),
                to: p.left.map_or(total, since),
                calls: calls.remove(&p.id).unwrap_or_default(),
            })
            .collect();
        cast
    }
}

/// Playback over a timeline. `model` is always exactly the lines up to `clock`.
pub struct Player {
    root: PathBuf,
    lines: Timeline,
    next: usize,
    pub clock: Duration,
    pub total: Duration,
    pub paused: bool,
    speed: usize,
    pub model: Model,
    pub cast: Cast,
}

impl Player {
    pub fn new(root: PathBuf, lines: Timeline, start: SystemTime) -> Self {
        let total = lines.last().map_or(Duration::ZERO, |l| l.0);
        let mut player = Self {
            model: Model::new(root.clone(), start),
            root,
            lines,
            next: 0,
            clock: Duration::ZERO,
            total,
            paused: false,
            speed: 1,
            cast: Cast::default(),
        };
        // Once through to learn who everyone turns out to be, then from the top.
        player.run_to(total);
        player.model.link();
        player.cast = Cast::new(&player.lines, &player.model, total);
        player.rewind();
        player.run_to(Duration::ZERO);
        player
    }

    fn rewind(&mut self) {
        let people: Vec<Person> = self.cast.tracks.iter().map(|t| t.person.clone()).collect();
        self.model = Model::with_cast(self.root.clone(), self.model.started, &people);
        self.next = 0;
    }

    /// The model to draw beside the whole timeline.
    pub fn split(&mut self) -> (&mut Model, &Cast) {
        (&mut self.model, &self.cast)
    }

    /// The time the office is drawn at: recorded time, not wall time.
    pub fn now(&self) -> SystemTime {
        self.model.started + self.clock
    }

    pub fn speed(&self) -> f64 {
        SPEEDS[self.speed]
    }

    pub fn faster(&mut self, up: bool) {
        self.speed = if up {
            (self.speed + 1).min(SPEEDS.len() - 1)
        } else {
            self.speed.saturating_sub(1)
        };
    }

    pub fn advance(&mut self, elapsed: Duration) {
        if !self.paused {
            self.run_to((self.clock + elapsed.mul_f64(self.speed())).min(self.total));
        }
    }

    /// Rebuilds from the start when going back, so the state is what it was then.
    pub fn seek(&mut self, to: Duration) {
        let to = to.min(self.total);
        if to < self.clock {
            self.rewind();
        }
        self.run_to(to);
    }

    /// To the next or previous board action, approval, arrival or departure.
    pub fn jump(&mut self, forward: bool) {
        // Steps back over the moment just jumped to while playing on.
        let near = self.clock.saturating_sub(Duration::from_millis(700));
        let stops = &self.cast.stops;
        let to = if forward {
            stops.iter().find(|s| **s > self.clock).copied()
        } else {
            stops.iter().rfind(|s| **s < near).copied()
        };
        self.seek(to.unwrap_or(if forward { self.total } else { Duration::ZERO }));
    }

    fn run_to(&mut self, to: Duration) {
        while let Some((at, line)) = self.lines.get(self.next).filter(|l| l.0 <= to) {
            let now = self.model.started + *at;
            self.model.tick(now);
            self.model.play(line, now);
            self.next += 1;
        }
        self.clock = to;
        self.model.tick(self.now());
    }
}
