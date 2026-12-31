//! Observed state: the reducer's scene, names, history and board. Every view reads this;
//! live hooks, replay and demo all write it through here.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use pixtuoid_core::state::{ActivityState, AgentSlot, MAX_FLOORS, ToolKind};
use pixtuoid_core::{AgentEvent, AgentId, Reducer, SceneState, Transport};
use serde_json::{Value, json};

use crate::theme::SLOTS;
use crate::{board, labels, record, replay};

/// History kept in memory; the log on disk keeps more.
const KEEP: usize = 4000;

/// This soon after a call an agent is between calls, not idle: what it does then is not
/// reported. A subagent lives only for its task, so its silence means less.
const BETWEEN: Duration = Duration::from_secs(20);
const CHILD_BETWEEN: Duration = Duration::from_secs(60);
/// A call shorter than this still shows for as long, so pictures do not flicker.
const HOLD: Duration = Duration::from_secs(1);
/// People remembered after they left.
const PAST: usize = 200;

/// One thing that happened, already reduced to safe fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub at: SystemTime,
    /// `None` for board entries: their authors are self-declared names.
    pub agent: Option<AgentId>,
    pub who: String,
    pub what: String,
    pub kind: String,
    /// The tool's own name; views show `labels::tool` of it.
    pub tool: Option<String>,
}

/// Everyone seen so far, here or gone.
#[derive(Debug, Clone)]
pub struct Person {
    pub id: AgentId,
    pub name: String,
    pub provider: String,
    /// Decides colour and looks. The provider does not.
    pub slot: usize,
    pub child: bool,
    pub joined: SystemTime,
    pub left: Option<SystemTime>,
    /// Its session said it ended; otherwise it only went quiet.
    pub ended: bool,
    pub calls: u32,
}

/// What a request for the user's attention is about.
enum Ask {
    Approval,
    Input,
    Nothing,
}

/// Claude Code sends every notification down the same path as an approval. The text tells
/// them apart; it is read here and never kept.
fn asked(provider: &str, reason: Option<&str>) -> Ask {
    let Some(reason) = reason.filter(|_| provider == "claude-code") else {
        return Ask::Approval;
    };
    let reason = reason.to_lowercase();
    if reason.contains("waiting for your input") {
        Ask::Input
    } else if ["permission", "approv", "needs your"]
        .iter()
        .any(|w| reason.contains(w))
    {
        Ask::Approval
    } else {
        Ask::Nothing
    }
}

pub struct Model {
    scope: record::Scope,
    pub reducer: Reducer,
    pub scene: SceneState,
    pub board: Value,
    pub history: VecDeque<Entry>,
    /// In the order they joined.
    pub people: Vec<Person>,
    /// Names and slots settled beforehand: a replay has already seen how it ends.
    cast: HashMap<AgentId, (String, usize)>,
    /// Agents that said they wait for the user's next message.
    asking: HashSet<AgentId>,
    /// The last call's activity and when it ended.
    held: HashMap<AgentId, (SystemTime, &'static str)>,
    /// When each agent was last between two calls with its turn still open.
    paused: HashMap<AgentId, SystemTime>,
    pub started: SystemTime,
    /// The moment being shown.
    pub now: SystemTime,
}

/// Strips control characters: names, folders and board text are all untrusted.
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

pub fn title_case(provider: &str) -> String {
    match provider {
        "claude-code" => "Claude".into(),
        other => {
            let mut chars = other.chars();
            chars.next().map_or_else(
                || "Agent".into(),
                |c| c.to_uppercase().chain(chars).collect(),
            )
        }
    }
}

fn activity(a: &AgentSlot) -> &'static str {
    match &a.state {
        ActivityState::Idle => "Idle",
        ActivityState::RequiresAction { .. } => "Needs approval",
        ActivityState::Running { item: None } => "Planning",
        ActivityState::Running { item: Some(tool) } => match tool.kind {
            ToolKind::Read => "Reading",
            ToolKind::Edit => "Editing",
            ToolKind::Bash => "Running command",
            ToolKind::Search => "Searching",
            ToolKind::Task => "Delegating",
            ToolKind::Other if tool.detail.as_deref() == Some("TodoWrite") => "Planning",
            ToolKind::Other => "Using a tool",
        },
    }
}

/// Symbol and word, so state never depends on colour alone.
fn status(a: &AgentSlot) -> (&'static str, &'static str) {
    match &a.state {
        ActivityState::Idle => ("○", "IDLE"),
        ActivityState::RequiresAction { .. } => ("!", "WAITING"),
        ActivityState::Running { .. } => ("●", "WORKING"),
    }
}

/// Time spent working, the call still running included: the reducer adds a call's time
/// only when it ends.
pub fn busy(a: &AgentSlot, now: SystemTime) -> Duration {
    let done = Duration::from_millis(a.running_ms);
    match a.state {
        ActivityState::Running { .. } => {
            done + now.duration_since(a.state_started_at).unwrap_or_default()
        }
        _ => done,
    }
}

impl Model {
    pub fn new(root: PathBuf, started: SystemTime) -> Self {
        Self {
            scope: record::Scope::new(root),
            reducer: Reducer::new(),
            scene: SceneState::new([64; MAX_FLOORS]),
            board: json!({"next": 1, "notices": [], "tasks": []}),
            history: VecDeque::new(),
            people: Vec::new(),
            cast: HashMap::new(),
            asking: HashSet::new(),
            held: HashMap::new(),
            paused: HashMap::new(),
            started,
            now: started,
        }
    }

    pub fn with_cast(root: PathBuf, started: SystemTime, people: &[Person]) -> Self {
        Self {
            cast: people
                .iter()
                .map(|p| (p.id, (p.name.clone(), p.slot)))
                .collect(),
            ..Self::new(root, started)
        }
    }

    /// Lets time pass: agents that left or went silent for good are taken off the floor.
    pub fn tick(&mut self, now: SystemTime) {
        self.now = now;
        self.reducer.tick(&mut self.scene, now);
        for p in self.people.iter_mut().filter(|p| p.left.is_none()) {
            if !self.scene.agents.contains_key(&p.id) {
                p.left = Some(now);
            }
        }
    }

    /// A live event. Returns the log line if it was in scope and worth keeping.
    pub fn take(
        &mut self,
        transport: Transport,
        event: AgentEvent,
        now: SystemTime,
    ) -> Option<Value> {
        self.apply(transport, event, now, None)
    }

    fn apply(
        &mut self,
        transport: Transport,
        event: AgentEvent,
        now: SystemTime,
        tool: Option<&Value>,
    ) -> Option<Value> {
        if !self.scope.admit(&event) {
            return None;
        }
        let id = event.agent_id();
        let ask = match &event {
            AgentEvent::UserActionRequest { reason, .. } => {
                let provider = self.scene.agents.get(&id).map_or("", |a| &*a.source);
                Some(asked(provider, reason.as_deref()))
            }
            _ => None,
        };
        if matches!(ask, Some(Ask::Nothing)) {
            return None;
        }
        let mut line = self.scope.record(&event, transport, now);
        if matches!(ask, Some(Ask::Input)) {
            // Not a block: the agent is done and it is the user's turn.
            if let Some(line) = &mut line {
                line["type"] = json!("input.requested");
            }
        } else {
            if let (AgentEvent::ToolUseEnd { .. }, Some(a)) = (&event, self.scene.agents.get(&id))
                && matches!(a.state, ActivityState::Running { item: Some(_) })
            {
                self.held.insert(id, (now, activity(a)));
            }
            self.reducer.apply(&mut self.scene, event, now, transport);
        }
        if let Some(line) = &mut line {
            // A recorded line already names its tool; a live one gets it from the hook.
            if let Some(tool) = tool.filter(|t| t.is_string()) {
                line["tool"] = tool.clone();
            }
            self.note(id, line, now);
            if let Some(p) = self.people.iter().find(|p| p.id == id) {
                (line["name"], line["look"]) = (json!(p.name), json!(p.slot));
            }
        }
        line
    }

    /// A line of a timeline (replay or demo): an agent event or a board action.
    pub fn play(&mut self, line: &Value, now: SystemTime) {
        if let Some(tool) = line["type"].as_str().and_then(|t| t.strip_prefix("board.")) {
            // A replayed task keeps the id it really had.
            if line["id"].is_u64() {
                self.board["next"] = line["id"].clone();
            }
            // A refused claim or a bad line changes nothing, as on a real board.
            let _ = board::apply(&mut self.board, tool, &line["args"], board::millis(now));
        } else if line["type"] == "input.requested" {
            if let Some(id) = replay::agent(line) {
                self.note(id, line, now);
            }
        } else if let Some(event) = replay::event(line) {
            if let (Some(id), Some(slot)) = (replay::agent(line), line["look"].as_u64()) {
                let name = clean(line["name"].as_str().unwrap_or_default());
                // What the log says someone was called, unless that name is taken here.
                if !name.is_empty() && self.people.iter().all(|p| p.id == id || p.name != name) {
                    self.cast.entry(id).or_insert((name, slot as usize));
                }
            }
            self.apply(Transport::Hook, event, now, line.get("tool"));
        }
    }

    /// Takes on a new person, or welcomes one back.
    fn meet(&mut self, id: AgentId, provider: String, child: bool, at: SystemTime) {
        if let Some(p) = self.people.iter_mut().find(|p| p.id == id) {
            if self.scene.agents.contains_key(&id) {
                (p.left, p.ended) = (None, false);
            }
            return;
        }
        let (name, slot) = self.cast.get(&id).cloned().unwrap_or_else(|| {
            let base = title_case(&provider);
            let name = (1..)
                .map(|n| match n {
                    1 => base.clone(),
                    n => format!("{base} {n}"),
                })
                .find(|name| self.people.iter().all(|p| p.name != *name))
                .unwrap_or_default();
            (name, self.free_slot(&provider, id))
        });
        if self.people.len() >= PAST
            && let Some(old) = self.people.iter().position(|p| p.left.is_some())
        {
            self.people.remove(old);
        }
        self.people.push(Person {
            id,
            name,
            provider,
            slot,
            child,
            joined: at,
            left: None,
            ended: false,
            calls: 0,
        });
    }

    /// The provider's usual colour if free, else one that follows from the session's id;
    /// nobody shares one until all are taken.
    fn free_slot(&self, provider: &str, id: AgentId) -> usize {
        let usual = match provider {
            "claude-code" => 0,
            "codex" => 1,
            "hermes" => 2,
            _ => id.raw() as usize % SLOTS,
        };
        let order = || {
            std::iter::once(usual).chain((0..SLOTS).map(move |n| (id.raw() as usize + n) % SLOTS))
        };
        let unused = |s: &usize| self.people.iter().all(|p| p.slot != *s);
        let vacant = |s: &usize| self.people.iter().all(|p| p.slot != *s || p.left.is_some());
        order()
            .find(unused)
            .or_else(|| order().find(vacant))
            .or_else(|| (SLOTS..).find(unused))
            .unwrap_or(usual)
    }

    fn note(&mut self, id: AgentId, line: &Value, at: SystemTime) {
        let provider = clean(line["provider"].as_str().unwrap_or("agent"));
        self.meet(id, provider, line["parent"].is_string(), at);
        let kind = line["type"].as_str().unwrap_or_default().to_string();
        let tool = line["tool"].as_str().map(clean);
        if let Some(p) = self.people.iter_mut().find(|p| p.id == id) {
            match kind.as_str() {
                "tool.started" => p.calls += 1,
                "session.ended" => (p.left, p.ended) = (Some(at), true),
                _ => {}
            }
        }
        match kind.as_str() {
            "agent.spawned" | "tool.completed" | "approval.resolved" => {
                self.paused.insert(id, at);
            }
            "turn.ended" | "session.ended" | "input.requested" => {
                self.paused.remove(&id);
            }
            _ => {}
        }
        if kind == "input.requested" {
            self.asking.insert(id);
        } else {
            self.asking.remove(&id);
        }
        let what = match kind.as_str() {
            "session.started" => "Joined the office".into(),
            "agent.spawned" => "Spawned as a subagent".into(),
            "session.ended" => "Left the office".into(),
            "tool.started" => tool
                .as_deref()
                .map_or_else(|| "Used a tool".into(), labels::tool),
            "tool.completed" => "Completed tool call".into(),
            "turn.started" => "Started a turn".into(),
            "turn.ended" => "Finished a turn".into(),
            "approval.requested" => "Waiting for approval".into(),
            "input.requested" => "Waiting for your input".into(),
            "approval.resolved" => "Approval resolved".into(),
            _ => return,
        };
        // Token readings and repeats are noise.
        let entry = Entry {
            at,
            agent: Some(id),
            who: self.name_of(&id),
            what,
            kind,
            tool,
        };
        self.history.push_back(entry);
        if self.history.len() > KEEP {
            self.history.pop_front();
        }
    }

    pub fn person(&self, id: AgentId) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    pub fn name_of(&self, id: &AgentId) -> String {
        self.person(*id)
            .map_or_else(|| "Agent".into(), |p| p.name.clone())
    }

    /// The latest person of this name, whoever is here first.
    pub fn named(&self, name: &str) -> Option<&Person> {
        let mut found = self
            .people
            .iter()
            .rev()
            .filter(|p| p.name.eq_ignore_ascii_case(name));
        let last = found.clone().next();
        found.find(|p| p.left.is_none()).or(last)
    }

    /// Colour and looks of a name; one only the board knows gets them from its letters.
    pub fn slot(&self, name: &str) -> usize {
        self.named(name).map_or_else(
            || name.to_lowercase().bytes().map(usize::from).sum(),
            |p| p.slot,
        )
    }

    /// Tool calls since the start, by everyone.
    pub fn calls(&self) -> u32 {
        self.people.iter().map(|p| p.calls).sum()
    }

    pub fn name(&self, a: &AgentSlot) -> String {
        self.name_of(&a.agent_id)
    }

    /// Between two calls of a turn nothing said has ended. What happens there is unknown.
    fn between(&self, a: &AgentSlot) -> bool {
        let limit = if a.parent_id.is_some() {
            CHILD_BETWEEN
        } else {
            BETWEEN
        };
        a.state == ActivityState::Idle
            && self
                .paused
                .get(&a.agent_id)
                .is_some_and(|t| self.now.duration_since(*t).unwrap_or_default() < limit)
    }

    pub fn activity(&self, a: &AgentSlot) -> &'static str {
        if self.between(a) {
            "Between calls"
        } else if a.state == ActivityState::Idle && self.asking.contains(&a.agent_id) {
            "Awaiting your input"
        } else {
            activity(a)
        }
    }

    /// `activity` for pictures: a call too short to see is held for a moment.
    pub fn shown(&self, a: &AgentSlot) -> &'static str {
        match self.held.get(&a.agent_id) {
            Some((at, word))
                if self.between(a) && self.now.duration_since(*at).unwrap_or_default() < HOLD =>
            {
                word
            }
            _ => self.activity(a),
        }
    }

    pub fn status(&self, a: &AgentSlot) -> (&'static str, &'static str) {
        if self.between(a) {
            ("◐", "ACTIVE")
        } else {
            status(a)
        }
    }

    /// When `id` had a call to board tool `tool` open.
    fn board_calls(&self, id: AgentId, tool: &str) -> Vec<(SystemTime, SystemTime)> {
        let mut open = 0;
        let (mut calls, mut waiting) = (Vec::new(), Vec::new());
        for e in self.history.iter().filter(|e| e.agent == Some(id)) {
            match e.kind.as_str() {
                "tool.started" => {
                    open += 1;
                    if e.tool.as_deref().map(labels::short) == Some(tool) {
                        waiting.push(e.at);
                    }
                }
                // Ends do not say which call they close: wait for the last.
                "tool.completed" if open > 0 => {
                    open -= 1;
                    if open == 0 {
                        calls.extend(waiting.drain(..).map(|from| (from, e.at)));
                    }
                }
                _ => {}
            }
        }
        calls.extend(waiting.into_iter().map(|from| (from, self.now.max(from))));
        calls
    }

    /// Gives an agent the name it signs the board with. Hooks do not carry that name, so it
    /// is matched by time: every action under the name must fall inside a call to that very
    /// tool by one agent, and by no other. Anything less certain stays unmatched.
    pub fn link(&mut self) {
        let events = board::events(&self.board);
        let mut names: Vec<&str> = events.iter().map(|e| e.who.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        let here: Vec<AgentId> = self.agents().iter().map(|a| a.agent_id).collect();
        let mut found = Vec::new();
        for name in names {
            if here
                .iter()
                .any(|id| self.name_of(id).eq_ignore_ascii_case(name))
            {
                continue;
            }
            // One set of possible authors per action; actions nobody here made say nothing.
            let mut sets = events
                .iter()
                .filter(|e| e.who == name && e.at >= self.started)
                .map(|e| {
                    let tool = e.kind.trim_start_matches("board.");
                    let made = |id: &&AgentId| {
                        self.board_calls(**id, tool)
                            .iter()
                            .any(|(from, to)| (*from..=*to).contains(&e.at))
                    };
                    here.iter().filter(made).copied().collect::<Vec<_>>()
                })
                .filter(|set| !set.is_empty());
            let Some(first) = sets.next() else { continue };
            let left = sets.fold(first, |mut left, set| {
                left.retain(|id| set.contains(id));
                left
            });
            if let [id] = left[..] {
                found.push((id, name.to_string()));
            }
        }
        for (id, name) in found {
            // Its first board name stays: an agent may not swallow a second one.
            let Some(p) = self.people.iter_mut().find(|p| p.id == id) else {
                continue;
            };
            let own = title_case(&p.provider);
            if p.name.split(' ').next() != Some(&own) {
                continue;
            }
            p.name.clone_from(&name);
            for e in self.history.iter_mut().filter(|e| e.agent == Some(id)) {
                e.who.clone_from(&name);
            }
        }
    }

    /// Agents in the order every view lists them.
    pub fn agents(&self) -> Vec<&AgentSlot> {
        let mut all: Vec<&AgentSlot> = self.scene.agents.values().collect();
        all.sort_by_key(|a| (a.created_at, a.agent_id));
        all
    }

    /// The open task whose self-declared owner is this agent's name or folder.
    pub fn task_of(&self, a: &AgentSlot) -> Option<&Value> {
        let name = self.name(a);
        let folder = a.cwd.file_name().unwrap_or_default().to_string_lossy();
        self.board["tasks"].as_array()?.iter().find(|t| {
            let owner = t["owner"].as_str().unwrap_or_default();
            t["done"] != true
                && (owner.eq_ignore_ascii_case(&name) || owner.eq_ignore_ascii_case(&folder))
        })
    }

    /// The newest `limit` agent and board events up to `until`, oldest first. Ends of
    /// calls are left out: they say nothing their starts did not.
    pub fn feed(&self, limit: usize, until: SystemTime) -> Vec<Entry> {
        let mut all: Vec<Entry> = self
            .history
            .iter()
            .rev()
            .filter(|e| e.kind != "tool.completed" && e.at <= until)
            .take(limit)
            .cloned()
            .collect();
        all.extend(
            board::events(&self.board)
                .into_iter()
                .filter(|e| e.at <= until),
        );
        all.sort_by_key(|e| e.at);
        all.split_off(all.len().saturating_sub(limit))
    }
}

/// Repeats by one agent as one entry with a count, at the time of the last. For display:
/// the history itself is not touched.
pub fn grouped(entries: Vec<Entry>) -> Vec<(Entry, usize)> {
    let mut out: Vec<(Entry, usize)> = Vec::new();
    for e in entries {
        let last = out.iter().rposition(|(o, _)| o.who == e.who);
        let same = last.filter(|&i| {
            let o = &out[i].0;
            o.kind == "tool.started" && (&o.kind, &o.what) == (&e.kind, &e.what)
        });
        let n = same.map_or(1, |i| out.remove(i).1 + 1);
        out.push((e, n));
    }
    out
}
