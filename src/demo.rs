//! `--demo`: a fixed story told as log lines and board actions, through the same pipeline
//! as a replay. No agent, socket, log or board file. Every screen labels it simulated.

use std::time::Duration;

use pixtuoid_core::AgentId;
use serde_json::{Value, json};

use crate::replay::Timeline;

pub const ROOT: &str = "/demo";
/// When the story is over; it starts again at the end of the script.
pub const SUMMARY_AT: Duration = Duration::from_secs(76);

/// Two sessions of one provider among others, told apart by name and looks.
const TEAM: [(&str, &str); 4] = [
    ("lead", "claude-code"),
    ("parser", "codex"),
    ("docs", "hermes"),
    ("bench", "claude-code"),
];

struct Story(Timeline);

impl Story {
    fn line(&mut self, ms: u64, line: Value) {
        self.0.push((Duration::from_millis(ms), line));
    }

    fn event(&mut self, ms: u64, who: &str, kind: &str, tool: Option<&str>) {
        let id = AgentId::from_transcript_path(&format!("/demo/{who}.jsonl"));
        let provider = TEAM.iter().find(|t| t.0 == who).map_or(who, |t| t.1);
        let mut line = json!({"type": kind, "agent": id.raw().to_string(), "provider": provider,
                              "session": format!("demo-{who}"), "folder": format!("{ROOT}/{who}"), "ts": ms});
        if let Some(tool) = tool {
            line["tool"] = json!(tool);
        }
        self.line(ms, line);
    }

    /// Back-to-back calls of 2.4 s each from `from` to `to` seconds.
    fn work(&mut self, who: &str, from: u64, to: u64, tools: &[&str]) {
        for (i, ms) in (from * 1000..to * 1000).step_by(2400).enumerate() {
            self.event(ms, who, "tool.started", Some(tools[i % tools.len()]));
            self.event(ms + 2300, who, "tool.completed", None);
        }
    }

    fn board(&mut self, secs: u64, tool: &str, args: Value) {
        self.line(
            secs * 1000,
            json!({"type": format!("board.{tool}"), "args": args}),
        );
    }
}

pub fn script() -> Timeline {
    let mut s = Story(Vec::new());
    let [lead, parser, docs, bench] = TEAM.map(|t| t.0);
    // Names as the office gives them: first come, first served per provider.
    let (claude, codex, hermes, second) = ("Claude", "Codex", "Hermes", "Claude 2");
    let say = |who: &str, text: &str| json!({"agent": who, "text": text});
    let take = |who: &str, id: u64| json!({"agent": who, "task_id": id});
    // 0-10 s: the team walks in and sits down.
    for (i, (who, _)) in TEAM.iter().enumerate() {
        s.event(600 + i as u64 * 700, who, "session.started", None);
    }
    // 10-25 s: everyone on their own work.
    s.work(lead, 5, 22, &["Read", "Grep", "Read"]);
    s.work(parser, 6, 24, &["Read", "Edit", "Bash"]);
    s.work(docs, 6, 25, &["TodoWrite", "Read", "Write"]);
    s.work(bench, 7, 29, &["Grep", "Read", "Edit"]);
    // 25-42 s: Claude splits the work, the others pick it up. Ids count notices too.
    s.board(
        24,
        "publish_notice",
        say(claude, "splitting the release work"),
    );
    s.board(26, "add_task", say(claude, "Add session parser tests"));
    s.board(28, "add_task", say(claude, "Update the docs"));
    s.board(30, "add_task", say(claude, "Benchmark timeline seeking"));
    s.board(31, "claim_task", take(codex, 2));
    s.board(33, "claim_task", take(hermes, 3));
    s.board(37, "claim_task", take(second, 4));
    s.work(docs, 39, 50, &["Read", "Edit"]);
    s.work(parser, 42, 47, &["Edit", "Bash"]);
    s.work(bench, 43, 59, &["Bash", "Read", "Edit"]);
    s.work(lead, 44, 52, &["Read", "Grep"]);
    // 42-58 s: Codex is blocked on an approval and says so; Hermes fixes the fixture.
    s.event(48_000, parser, "approval.requested", None);
    s.board(
        50,
        "publish_notice",
        say(codex, "waiting on approval, the fixture is broken too"),
    );
    s.board(51, "complete_task", take(hermes, 3));
    s.board(53, "add_task", say(claude, "Repair the parser fixture"));
    s.board(55, "claim_task", take(hermes, 6));
    s.work(docs, 56, 62, &["Edit", "Bash"]);
    s.event(58_000, parser, "approval.resolved", None);
    s.work(parser, 59, 65, &["Bash", "Edit"]);
    s.work(lead, 58, 66, &["Read"]);
    // 58-75 s: tasks land and people wind down.
    s.board(60, "complete_task", take(second, 4));
    s.board(63, "complete_task", take(hermes, 6));
    s.board(66, "complete_task", take(codex, 2));
    s.board(67, "publish_notice", say(claude, "all four tasks are in"));
    for (who, _) in TEAM {
        s.event(68_000, who, "turn.ended", None);
    }
    s.line(88_000, json!({"type": "end"}));
    s.0.sort_by_key(|l| l.0);
    s.0
}
