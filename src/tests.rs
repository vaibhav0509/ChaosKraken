use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tokio::io::AsyncWriteExt;

use pixtuoid_core::SceneState;

use super::*;

fn hook(source: &str, session: &str, cwd: &str, name: &str) -> String {
    serde_json::json!({
        "_pixtuoid_source": source,
        "hook_event_name": name,
        "session_id": session,
        "transcript_path": format!("/p/{session}.jsonl"),
        "cwd": cwd,
        "tool_name": "Bash",
        "tool_use_id": "t1",
        "tool_input": {"command": "echo SECRET"}
    })
    .to_string()
        + "\n"
}

const NOW: std::time::Duration = Duration::from_secs(42);

fn screen(model: &Model, tab: Tab, size: (u16, u16), office: &office::Office) -> String {
    let playback = (tab == Tab::Replay).then_some(ui::Playback {
        clock: NOW,
        total: NOW * 2,
        speed: 1.0,
        paused: false,
    });
    let story = Player::new(demo::ROOT.into(), demo::script(), model.started);
    let ui = Ui {
        tab,
        ..Ui::default()
    };
    let mut term = Terminal::new(TestBackend::new(size.0, size.1)).unwrap();
    term.draw(|f| {
        ui::draw(
            f,
            &ui::View {
                model,
                ui: &ui,
                mode: Mode::Live,
                title: "repo",
                playback,
                cast: Some(&story.cast),
                summary: false,
                now: model.started + NOW,
                terms: &[],
            },
            office,
        )
    })
    .unwrap();
    term.backend().to_string()
}

/// Sends real hook lines through the socket into an `App`, then checks screen and log.
#[tokio::test]
async fn two_providers_show_and_log_holds_only_in_scope_metadata() {
    // Short /tmp path: Unix socket paths are length limited.
    let dir = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
    let socket = dir.path().join("h.sock");
    let (owner, mut owner_rx) = listen(socket.clone());
    tokio::time::sleep(Duration::from_millis(200)).await;
    // The second listener subscribes, as swarm does beside a running Pixtuoid.
    let (subscriber, mut rx) = listen(socket.clone());
    tokio::time::sleep(Duration::from_millis(200)).await;

    let lines = [
        hook("claude-code", "a", "/repo/one", "SessionStart"),
        hook("claude-code", "a", "/repo/one", "PreToolUse"),
        hook("codex", "b", "/repo/two", "SessionStart"),
        hook("claude-code", "w", "/work/private", "SessionStart"),
        hook("claude-code", "x", "/repo/../work", "SessionStart"),
    ];
    for line in lines {
        let mut s = tokio::net::UnixStream::connect(&socket).await.unwrap();
        s.write_all(line.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let log = record::Log::open(dir.path(), "/repo".as_ref()).unwrap();
    // A second window on the same folder sees everything and writes nothing.
    let second = record::Log::open(dir.path(), "/repo".as_ref()).unwrap();
    let mut other = Model::new("/repo".into(), SystemTime::now());
    let mut model = Model::new("/repo".into(), SystemTime::now());
    while let Ok(Some((t, ev))) = tokio::time::timeout(Duration::from_millis(300), rx.recv()).await
    {
        take(&mut model, &log, t, ev.clone()).unwrap();
        take(&mut other, &second, t, ev).unwrap();
    }
    assert!(owner_rx.try_recv().is_ok(), "owner keeps receiving too");

    let office = office::Office::new();
    let shown = screen(&model, Tab::Mission, (140, 40), &office);
    assert!(
        ["Claude", "Codex", "one", "two"]
            .iter()
            .all(|w| shown.contains(w)),
        "{shown}"
    );
    assert!(shown.contains("Running command"), "{shown}");

    let logged = record::read(dir.path());
    assert_eq!(logged.matches("session.started").count(), 2, "{logged}");
    assert!(
        logged.contains("tool.started") && logged.contains(r#""tool":"Bash""#),
        "{logged}"
    );
    assert!(
        !logged.contains("SECRET")
            && !logged.contains(r#""session":"w""#)
            && !logged.contains(r#""session":"x""#),
        "{logged}"
    );
    assert!(!format!("{:?}", model.history).contains("SECRET"));
    assert_eq!(model.scene.agents.len(), 2, "{shown}");

    // What was logged plays back to the same agents, for this folder only.
    let none = serde_json::json!({});
    let recorded = replay::load(&logged, "/repo", &none);
    let mut player = Player::new("/repo".into(), recorded, SystemTime::now());
    player.seek(player.total);
    let ids = |s: &SceneState| s.agents.keys().copied().collect::<Vec<_>>();
    assert_eq!(ids(&player.model.scene), ids(&model.scene));
    assert!(replay::load(&logged, "/elsewhere", &none).is_empty());
    owner.abort();
    subscriber.abort();
}

fn states(model: &Model) -> Vec<(String, &'static str, u32)> {
    model
        .agents()
        .iter()
        .map(|a| (model.name(a), model.activity(a), a.tool_call_count))
        .collect()
}

/// The story reaches each phase, and seeking back and forth gives the same state.
#[test]
fn demo_story_is_deterministic_and_seekable() {
    let start = SystemTime::now();
    let mut player = Player::new(demo::ROOT.into(), demo::script(), start);
    let at = Duration::from_secs;

    player.seek(at(54));
    let blocked = states(&player.model);
    let waiting: Vec<_> = blocked.iter().filter(|a| a.1 == "Needs approval").collect();
    assert_eq!(
        (waiting.len(), waiting[0].0.as_str()),
        (1, "Codex"),
        "{blocked:?}"
    );
    assert_eq!(player.model.board["tasks"][0]["owner"], "Codex");

    let tools: Vec<_> = player
        .model
        .history
        .iter()
        .filter_map(|e| e.tool.as_deref())
        .collect();
    assert!(
        tools.contains(&"Read") && tools.contains(&"Bash"),
        "{tools:?}"
    );

    player.seek(demo::SUMMARY_AT);
    let end = states(&player.model);
    assert_eq!(end.len(), 4, "{end:?}");
    assert!(end.iter().all(|a| a.1 == "Idle"), "{end:?}");
    let done = player.model.board["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["done"] == true)
        .count();
    assert_eq!(done, 4);

    player.seek(at(54));
    assert_eq!(states(&player.model), blocked);
}

/// A call still running counts as busy time.
#[test]
fn busy_time_includes_the_running_call() {
    let mut player = Player::new(demo::ROOT.into(), demo::script(), SystemTime::now());
    player.seek(Duration::from_millis(6000));
    let claude = player.model.agents()[0];
    let busy = model::busy(claude, player.now());
    assert!(
        busy > Duration::from_millis(claude.running_ms) && busy <= Duration::from_secs(1),
        "{busy:?}"
    );
}

/// A board written to disk replays to the same owners and ids.
#[test]
fn replay_rebuilds_the_board_from_its_timestamps() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.json");
    let call = |tool: &str, args: serde_json::Value| board::call(&path, tool, &args).unwrap();
    call(
        "publish_notice",
        serde_json::json!({"agent": "a", "text": "hi"}),
    );
    call("add_task", serde_json::json!({"agent": "a", "text": "one"}));
    call(
        "claim_task",
        serde_json::json!({"agent": "b", "task_id": 2}),
    );
    call(
        "complete_task",
        serde_json::json!({"agent": "b", "task_id": 2}),
    );
    let log = r#"{"root":"/r","ts":1,"type":"session.started","agent":"7","provider":"codex","session":"s","folder":"/r"}"#;
    let mut player = Player::new(
        "/r".into(),
        replay::load(log, "/r", &board::read(&path)),
        SystemTime::now(),
    );
    player.seek(player.total);
    let task = &player.model.board["tasks"][0];
    assert_eq!(
        (&task["id"], &task["owner"], &task["done"]),
        (&2.into(), &"b".into(), &true.into())
    );
}

/// Every view draws at every size, with agents and without, and the theme key recolours.
#[test]
fn all_views_fit_every_size_and_follow_the_theme() {
    let start = SystemTime::now();
    let mut player = Player::new(demo::ROOT.into(), demo::script(), start);
    let mut office = office::Office::new();
    player.seek(Duration::from_secs(45));
    let empty = Model::new("/repo".into(), start);
    let sizes = [
        (20, 5),
        (60, 18),
        (80, 24),
        (100, 30),
        (120, 40),
        (160, 50),
        (200, 60),
        (213, 55),
        (300, 80),
    ];
    for size in sizes {
        for tab in Tab::ALL {
            let area = ui::areas(
                ratatui::layout::Rect::new(0, 0, size.0, size.1),
                tab,
                4,
                ui::Pane::None,
            )
            .office;
            let now = player.now();
            office.render(&player.model, area, now, 0);
            screen(&player.model, tab, size, &office);
            screen(&empty, tab, size, &office);
        }
    }
    let medium = ui::areas(
        ratatui::layout::Rect::new(0, 0, 100, 30),
        Tab::Office,
        4,
        ui::Pane::None,
    )
    .office;
    office.render(&player.model, medium, player.model.started, 0);
    assert!(office.drawn(), "{medium:?}");
    let small = ui::areas(
        ratatui::layout::Rect::new(0, 0, 80, 24),
        Tab::Office,
        4,
        ui::Pane::None,
    )
    .office;
    let now = player.now();
    office.render(&player.model, small, now, 0);
    let shown = screen(&player.model, Tab::Office, (80, 24), &office);
    assert!(
        shown.contains("enlarge the terminal") && shown.contains("Codex"),
        "{shown}"
    );
    let area = ui::areas(
        ratatui::layout::Rect::new(0, 0, 160, 50),
        Tab::Office,
        4,
        ui::Pane::None,
    )
    .office;
    // Let the characters walk in.
    for tenth in 400..=520 {
        player.seek(Duration::from_millis(tenth * 100));
        let now = player.now();
        office.render(&player.model, area, now, 0);
    }
    let shown = screen(&player.model, Tab::Office, (160, 50), &office);
    for want in [
        '▀'.to_string(),
        "SHARED BOARD".into(),
        "EVENTS".into(),
        "Codex".into(),
    ] {
        assert!(shown.contains(&want), "{want}: {shown}");
    }
    assert!(screen(&player.model, Tab::Board, (120, 40), &office).contains("IN PROGRESS · 2"));
    assert!(screen(&player.model, Tab::Collaboration, (120, 40), &office).contains("SHARED BOARD"));
    assert!(
        screen(&empty, Tab::Collaboration, (120, 40), &office)
            .contains("No collaboration observed yet")
    );
    if let Ok(dir) = std::env::var("SWARM_SNAPSHOT") {
        for (i, tab) in Tab::ALL.into_iter().enumerate() {
            std::fs::write(
                format!("{dir}/view{i}.txt"),
                screen(&player.model, tab, (160, 50), &office),
            )
            .unwrap();
        }
    }
    let ours = office.pixels();
    office.next_theme();
    let now = player.now();
    office.render(&player.model, area, now, 0);
    assert_ne!(office.pixels(), ours);
}

/// Through the whole demo, at every supported size: everyone is in the picture, each
/// name touches its own character's column, stays in the room and covers no other name.
#[test]
fn labels_stay_on_their_characters() {
    use ratatui::layout::Rect;
    for (w, h) in [(100, 30), (120, 40), (160, 50), (213, 55), (300, 80)] {
        let mut player = Player::new(demo::ROOT.into(), demo::script(), SystemTime::now());
        let mut office = office::Office::new();
        let area = ui::areas(Rect::new(0, 0, w, h), Tab::Office, 4, ui::Pane::None).office;
        let (mut frames, mut named) = (0, 0);
        for tick in 16..430u64 {
            player.seek(Duration::from_millis(tick * 200));
            office.render(&player.model, area, player.now(), 1);
            let count = player.model.scene.agents.len();
            assert_eq!(office.present(), count, "{w}x{h} at {tick}");
            let columns = office.columns(area);
            let inside = |x: &u16| (3..=area.right() - 4).contains(x);
            assert!(
                columns.values().all(inside),
                "{w}x{h} at {tick}: {columns:?}"
            );
            let labels = office.labels(area, &player.model, 1);
            frames += count;
            named += labels.len();
            for (i, l) in labels.iter().enumerate() {
                let r = l.area;
                let x = columns[&l.id];
                assert!(
                    x + 8 >= r.x && x <= r.right() + 8 && area.union(r) == area,
                    "{w}x{h} at {tick}: {r:?} for column {x}"
                );
                assert!(
                    labels[i + 1..].iter().all(|o| !o.area.intersects(r)),
                    "{w}x{h} at {tick}"
                );
            }
        }
        // A name may give way for a moment when two people pass, not more.
        assert!(named * 100 >= frames * 99, "{w}x{h}: {named} of {frames}");
    }
}

#[test]
fn only_one_agent_wins_a_claim() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.json");
    let call = |tool: &str, args: serde_json::Value| board::call(&path, tool, &args);
    call(
        "add_task",
        serde_json::json!({"agent": "a", "text": "ship\u{1b}[2J"}),
    )
    .unwrap();
    let wins = std::thread::scope(|s| {
        let claims: Vec<_> = (0..8)
            .map(|i| {
                s.spawn(move || {
                    call(
                        "claim_task",
                        serde_json::json!({"agent": format!("w{i}"), "task_id": 1}),
                    )
                })
            })
            .collect();
        claims
            .into_iter()
            .filter_map(|c| c.join().unwrap().ok())
            .count()
    });
    assert_eq!(wins, 1);
    let listed = call("list_board", serde_json::Value::Null).unwrap();
    assert!(
        listed.contains("ship[2J") && !listed.contains("\\u001b"),
        "{listed}"
    );
    assert!(
        call(
            "complete_task",
            serde_json::json!({"agent": "nobody", "task_id": 1})
        )
        .is_err()
    );
}

#[test]
fn mcp_answers_requests_and_ignores_notifications() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.json");
    let ask = |m: serde_json::Value| mcp::handle(&path, &m);
    assert!(ask(serde_json::json!({"method": "notifications/initialized"})).is_none());
    let listed = ask(serde_json::json!({"id": 1, "method": "tools/list"})).unwrap();
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 6);
    let hello = ask(serde_json::json!({"id": 0, "method": "initialize"})).unwrap();
    let told = hello["result"]["instructions"].as_str().unwrap();
    // Every tool the instructions send agents to must exist.
    for tool in listed["result"]["tools"].as_array().unwrap() {
        assert!(told.contains(tool["name"].as_str().unwrap()), "{tool}");
    }
    let posted = ask(serde_json::json!({"id": 2, "method": "tools/call",
        "params": {"name": "publish_notice", "arguments": {"agent": "a", "text": "hi"}}}))
    .unwrap();
    assert_eq!(posted["result"]["isError"], false);
    assert_eq!(board::read(&path)["notices"][0]["text"], "hi");
}

#[test]
fn tasks_wait_for_others_and_can_be_given_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.json");
    let by = |agent: &str, tool: &str, mut args: serde_json::Value| {
        args["agent"] = agent.into();
        board::call(&path, tool, &args)
    };
    let id = |n: u64| serde_json::json!({"task_id": n});
    let add = |after: serde_json::Value| {
        by(
            "a",
            "add_task",
            serde_json::json!({"text": "x", "after": after}),
        )
    };
    add(serde_json::Value::Null).unwrap();
    add(serde_json::json!([1])).unwrap();
    for wrong in [
        serde_json::json!([9]),
        serde_json::json!(["1"]),
        serde_json::json!(1),
    ] {
        assert!(add(wrong).is_err());
    }
    let refused = by("b", "claim_task", id(2)).unwrap_err().to_string();
    assert!(refused.contains("#01"), "{refused}");

    by("b", "claim_task", id(1)).unwrap();
    assert!(by("c", "release_task", id(1)).is_err());
    by("b", "release_task", id(1)).unwrap();
    by("c", "claim_task", id(1)).unwrap();
    by("c", "complete_task", id(1)).unwrap();
    assert!(by("c", "release_task", id(1)).is_err());
    by("b", "claim_task", id(2)).unwrap();
}

#[test]
fn a_reader_can_ask_for_only_what_changed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.json");
    let act = |tool: &str, args: serde_json::Value| board::call(&path, tool, &args).unwrap();
    let list = |since: u64| -> (u64, usize, Vec<u64>) {
        let said = act("list_board", serde_json::json!({"since": since}));
        let board: serde_json::Value =
            serde_json::from_str(said.split_once('\n').unwrap().1).unwrap();
        let tasks = board["tasks"].as_array().unwrap().iter();
        (
            board["now"].as_u64().unwrap(),
            board["notices"].as_array().unwrap().len(),
            tasks.map(|t| t["id"].as_u64().unwrap()).collect(),
        )
    };
    let text = serde_json::json!({"agent": "a", "text": "x"});
    act("add_task", text.clone());
    act("add_task", text.clone());
    act("publish_notice", text);
    let (now, notices, tasks) = list(0);
    assert_eq!((notices, tasks), (1, vec![1, 2]));
    assert_eq!(list(now), (now, 0, vec![]));
    let claim = serde_json::json!({"agent": "b", "task_id": 1});
    act("claim_task", claim.clone());
    assert_eq!(list(now), (now + 1, 0, vec![1]));
    act("release_task", claim);
    assert_eq!(list(now + 1), (now + 2, 0, vec![1]));
    // From a board that has since been deleted: everything, not nothing.
    assert_eq!(list(999).2, [1, 2]);
}

/// Real subagents spend most of their time between calls: not idle, and not claimed to work.
#[test]
fn an_agent_between_calls_is_active_until_that_lasts() {
    let line = |ts: u64, kind: &str, more: serde_json::Value| {
        let mut l = serde_json::json!({"ts": ts, "type": kind, "agent": "7", "root": "/r",
            "provider": "claude-code", "session": "s", "folder": "/r"});
        l.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        l.to_string()
    };
    let none = serde_json::json!({});
    let log = [
        line(1000, "session.started", none.clone()),
        line(1500, "tool.started", serde_json::json!({"tool": "Read"})),
        line(1600, "tool.completed", none.clone()),
    ]
    .join("\n");
    let mut p = Player::new(
        "/r".into(),
        replay::load(&log, "/r", &none),
        SystemTime::now(),
    );
    p.seek(p.total);
    let ended = p.now();
    let mut at = |secs| {
        p.model.now = ended + Duration::from_secs(secs);
        p.model.reducer.tick(&mut p.model.scene, p.model.now);
        let a = p.model.agents()[0];
        (p.model.activity(a), p.model.status(a).1)
    };
    assert_eq!(at(10), ("Between calls", "ACTIVE"));
    assert_eq!(at(30), ("Idle", "IDLE"));
}

/// Two subagents sign the board with names of their own: each gets its name, and only one
/// card, when the times prove it. When they do not, nobody is guessed.
#[test]
fn board_names_are_matched_to_agents_only_when_certain() {
    let start = SystemTime::now();
    let play = |calls: [(u64, u64); 2]| {
        let base = 1_800_000_000_000u64;
        let mut lines = Vec::new();
        for (id, (from, to)) in ["7", "8"].iter().zip(calls) {
            for (ts, kind) in [
                (0, "session.started"),
                (from, "tool.started"),
                (to, "tool.completed"),
            ] {
                lines.push(
                    serde_json::json!({"ts": base + ts, "type": kind, "agent": id,
                    "root": "/r", "provider": "claude-code", "session": id, "folder": "/r",
                    "tool": "mcp__swarm__publish_notice"})
                    .to_string(),
                );
            }
        }
        let notice =
            |by: &str, at: u64| serde_json::json!({"by": by, "text": "x", "at": base + at});
        let board = serde_json::json!({"next": 3, "tasks": [],
            "notices": [notice("keys", 150), notice("replay", 550)]});
        let mut p = Player::new(
            "/r".into(),
            replay::load(&lines.join("\n"), "/r", &board),
            start,
        );
        p.seek(p.total);
        let model = &p.model;
        let names: Vec<_> = model.agents().iter().map(|a| model.name(a)).collect();
        names
    };
    assert_eq!(play([(100, 200), (500, 600)]), ["keys", "replay"]);
    assert_eq!(play([(100, 600), (110, 610)]), ["Claude", "Claude 2"]);
}

/// Two windows recording one agent, and an agent already at work when recording began.
#[test]
fn replay_counts_shared_agents_once_and_starts_late_ones() {
    let line = |root: &str, ts: u64| {
        serde_json::json!({"ts": ts, "type": "tool.started", "agent": "7", "root": root,
            "provider": "claude-code", "session": "s", "folder": "/r/a", "tool": "Read"})
        .to_string()
    };
    let log = [line("/", 1000), line("/r", 1001)].join("\n");
    let none = serde_json::json!({});
    for root in ["/", "/r"] {
        let mut p = Player::new(
            root.into(),
            replay::load(&log, root, &none),
            SystemTime::now(),
        );
        p.seek(p.total);
        let agents = p.model.agents();
        assert_eq!((agents.len(), agents[0].tool_call_count), (1, 1), "{root}");
    }
}

/// Every moment of the demo is the same whether reached by playing, jumping or going back.
#[test]
fn seeking_rebuilds_the_same_state_from_any_direction() {
    let start = SystemTime::now();
    let new = || Player::new(demo::ROOT.into(), demo::script(), start);
    let seen = |p: &Player| {
        let m = &p.model;
        let people: Vec<_> = m
            .people
            .iter()
            .map(|p| (p.name.clone(), p.slot, p.calls))
            .collect();
        (states(m), people, m.board.clone(), m.history.len())
    };
    let (mut played, mut back) = (new(), new());
    back.seek(back.total);
    let mut forward = Vec::new();
    for _ in 0..88 {
        played.advance(Duration::from_secs(1));
        forward.push((played.clock, seen(&played)));
    }
    for (clock, was) in forward.iter().rev() {
        back.seek(*clock);
        assert_eq!(&seen(&back), was, "at {clock:?}");
    }
    // Jumping lands on events, both ways, and ends at the ends.
    let mut p = new();
    p.jump(true);
    assert_eq!(p.clock, Duration::from_millis(600));
    p.seek(Duration::from_secs(30));
    p.jump(false);
    assert_eq!(p.clock, Duration::from_secs(28));
    p.seek(p.total);
    p.jump(true);
    assert_eq!(p.clock, p.total);
}

/// Colour and name belong to the session, and a recording keeps them.
#[test]
fn sessions_of_one_provider_look_different_and_replay_the_same() {
    let mut p = Player::new(demo::ROOT.into(), demo::script(), SystemTime::now());
    p.seek(p.total);
    let slots: std::collections::HashSet<_> = p.model.people.iter().map(|p| p.slot).collect();
    assert_eq!(slots.len(), 4);
    let line = |ts: u64, agent: &str, look: u64, name: &str| {
        serde_json::json!({"ts": ts, "type": "tool.started", "agent": agent, "root": "/r", "tool": "Read",
            "provider": "claude-code", "session": agent, "folder": "/r", "name": name, "look": look})
        .to_string()
    };
    let log = [line(1, "7", 5, "Claude 3"), line(2, "8", 0, "Claude")].join("\n");
    let lines = replay::load(&log, "/r", &serde_json::json!({}));
    let p = Player::new("/r".into(), lines, SystemTime::now());
    let kept: Vec<_> = p
        .cast
        .tracks
        .iter()
        .map(|t| (t.person.name.as_str(), t.person.slot))
        .collect();
    assert_eq!(kept, [("Claude 3", 5), ("Claude", 0)]);
}

fn notification(message: &str) -> serde_json::Value {
    serde_json::json!({"_pixtuoid_source": "claude-code", "hook_event_name": "Notification",
        "session_id": "a", "transcript_path": "/p/a.jsonl", "cwd": "/repo", "message": message})
}

/// Only a notification about an approval is one, and an answered one is over in a replay too.
#[test]
fn notifications_are_not_all_approvals() {
    use pixtuoid_core::source::decoder::decode_hook_payload;
    let start = SystemTime::now();
    let mut m = Model::new("/repo".into(), start);
    let mut send = |v: serde_json::Value, secs| {
        let now = start + Duration::from_secs(secs);
        let lines: Vec<_> = decode_hook_payload(v)
            .unwrap()
            .into_iter()
            .filter_map(|e| m.take(Transport::Hook, e, now))
            .collect();
        m.tick(now);
        (m.activity(m.agents()[0]), lines)
    };
    let begin = serde_json::from_str(&hook("claude-code", "a", "/repo", "SessionStart")).unwrap();
    assert_eq!(send(begin, 0).0, "Idle");
    let (now, lines) = send(notification("Claude Code login successful"), 1);
    assert_eq!((now, lines.len()), ("Idle", 0));
    let (now, lines) = send(notification("Claude is waiting for your input"), 2);
    assert_eq!((now, lines.len()), ("Awaiting your input", 1));
    assert!(!lines[0].to_string().contains("waiting for"), "{lines:?}");
    let (now, lines) = send(notification("Claude needs your permission to use Bash"), 3);
    assert_eq!((now, lines.len()), ("Needs approval", 1));
    assert!(!lines[0].to_string().contains("permission"), "{lines:?}");

    let line = |ts: u64, kind: &str| {
        serde_json::json!({"ts": ts, "type": kind, "agent": "7", "root": "/r", "tool": "Bash",
            "provider": "codex", "session": "s", "folder": "/r"})
        .to_string()
    };
    let log = [
        line(1, "session.started"),
        line(2, "approval.requested"),
        line(900, "approval.resolved"),
    ];
    let lines = replay::load(&log.join("\n"), "/r", &serde_json::json!({}));
    let mut p = Player::new("/r".into(), lines, start);
    p.seek(Duration::from_millis(500));
    assert_eq!(p.model.activity(p.model.agents()[0]), "Needs approval");
    p.seek(p.total);
    assert_ne!(p.model.activity(p.model.agents()[0]), "Needs approval");
}

#[test]
fn a_board_never_loses_open_tasks_or_overwrites_what_it_cannot_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.json");
    let add = || {
        board::call(
            &path,
            "add_task",
            &serde_json::json!({"agent": "a", "text": "x"}),
        )
    };
    let tasks: Vec<_> = (1..=200)
        .map(|id| {
            serde_json::json!({"id": id, "title": "t", "added_by": "a", "owner": "a",
            "done": id == 90, "at": 1})
        })
        .collect();
    let full = serde_json::json!({"next": 201, "notices": [], "tasks": tasks});
    std::fs::write(&path, full.to_string()).unwrap();
    add().unwrap();
    let ids: Vec<_> = board::read(&path)["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_u64().unwrap())
        .collect();
    assert!(ids.contains(&1) && !ids.contains(&90) && ids.contains(&201));
    assert!(add().unwrap_err().to_string().contains("unfinished"));

    std::fs::write(&path, "{ half a fi").unwrap();
    assert!(add().is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ half a fi");
}

/// Nobody walks through anybody for long, and everybody arrives.
#[test]
fn people_walk_around_each_other_and_arrive() {
    for (w, h) in [(100, 30), (120, 40), (160, 50), (213, 55)] {
        let mut player = Player::new(demo::ROOT.into(), demo::script(), SystemTime::now());
        let mut office = office::Office::new();
        let area = ui::areas(
            ratatui::layout::Rect::new(0, 0, w, h),
            Tab::Office,
            4,
            ui::Pane::None,
        )
        .office;
        // Where each walker was when last seen to have got anywhere.
        let mut walking: std::collections::HashMap<_, ((i32, i32), u64)> = Default::default();
        let (mut overlaps, mut frames) = (0, 0);
        for tick in 0..1280u64 {
            player.seek(Duration::from_millis(tick * 66));
            office.render(&player.model, area, player.now(), 0);
            let up = office.standing();
            walking.retain(|id, _| up.iter().any(|u| u.0 == *id));
            for (i, (id, a, there)) in up.iter().enumerate() {
                let (from, since) = walking.entry(*id).or_insert((*a, tick));
                if *there || (a.0 - from.0).abs() + (a.1 - from.1).abs() > 6 {
                    (*from, *since) = (*a, tick);
                }
                // 15 frames a second: 4 s.
                assert!(tick - *since < 60, "{w}x{h}: stuck at {a:?}, tick {tick}");
                for (_, b, _) in &up[i + 1..] {
                    frames += 1;
                    let apart = (a.0 - b.0).abs() >= 6 || (a.1 - b.1).abs() >= 3;
                    overlaps += u32::from(!apart && a.0 > 0 && b.0 > 0);
                }
            }
        }
        // The smallest office has no room to step aside in.
        let allowed = if w < 120 { 25 } else { 50 };
        eprintln!("{w}x{h}: {overlaps} of {frames} overlap");
        assert!(
            overlaps * allowed <= frames,
            "{w}x{h}: {overlaps} of {frames}"
        );
    }
}

/// Routes keep to the floor except for the last steps to and from a seat.
#[test]
fn routes_do_not_cross_furniture() {
    for (w, h, agents) in [(72, 56, 4), (116, 76, 4), (116, 76, 8), (153, 80, 6)] {
        let crossed = office::crossings(w, h, agents);
        assert!(crossed.is_empty(), "{w}x{h} for {agents}: {crossed:?}");
    }
}

#[test]
fn repeats_fold_and_tools_read_as_words() {
    let entry = |who: &str, what: &str| model::Entry {
        at: SystemTime::now(),
        agent: None,
        who: who.into(),
        what: what.into(),
        kind: "tool.started".into(),
        tool: None,
    };
    let list = vec![
        entry("a", "Read file"),
        entry("b", "Search"),
        entry("a", "Read file"),
        entry("a", "Edit file"),
    ];
    let folded: Vec<_> = model::grouped(list)
        .into_iter()
        .map(|(e, n)| (e.who, e.what, n))
        .collect();
    assert_eq!(
        folded,
        [
            ("b".into(), "Search".into(), 1),
            ("a".into(), "Read file".into(), 2),
            ("a".to_string(), "Edit file".to_string(), 1)
        ]
    );
    assert_eq!(labels::tool("mcp__swarm__claim_task"), "Board · Claim task");
    assert_eq!(
        labels::tool("mcp__github__list_issues"),
        "Github · List issues"
    );
    assert_eq!(labels::tool("Grep"), "Search");
    assert_eq!(labels::tool("SomethingNew"), "SomethingNew");
}

/// An office everyone has left says so, and what happened stays on screen.
#[test]
fn an_ended_session_keeps_its_history() {
    let line = |ts: u64, kind: &str| {
        serde_json::json!({"ts": ts, "type": kind, "agent": "7", "root": "/r", "tool": "Read",
            "provider": "claude-code", "session": "s", "folder": "/r\u{1b}[31m"})
        .to_string()
    };
    let log = [
        line(1000, "session.started"),
        line(1100, "tool.started"),
        line(1200, "tool.completed"),
        line(1300, "session.ended"),
    ];
    let lines = replay::load(&log.join("\n"), "/", &serde_json::json!({}));
    let mut p = Player::new("/".into(), lines, SystemTime::now());
    p.seek(p.total);
    let later = p.now() + Duration::from_secs(60);
    p.model.tick(later);
    assert!(p.model.agents().is_empty());
    let office = office::Office::new();
    let shown = screen(&p.model, Tab::Office, (160, 50), &office);
    assert!(
        shown.contains("SESSION ENDED") && shown.contains("1  tool calls observed"),
        "{shown}"
    );
    let table = screen(&p.model, Tab::Mission, (160, 50), &office);
    assert!(
        table.contains("No active agents") && table.contains("LEFT"),
        "{table}"
    );
    assert!(!shown.contains('\u{1b}') && !table.contains('\u{1b}'));
}

/// Reads the terminal until `done` holds, as the main loop would.
async fn until(t: &mut Term, done: impl Fn(&Term) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(t) {
        assert!(Instant::now() < deadline, "got: {}", t.text());
        t.poll().await;
    }
}

fn sh(script: &str) -> Term {
    let mut cmd = portable_pty::CommandBuilder::new("/bin/sh");
    cmd.args(["-c", script]);
    Term::start(cmd, Path::new("/tmp"), "s".into()).unwrap()
}

#[tokio::test]
async fn a_terminal_takes_input_resizes_answers_and_exits() {
    let mut t = sh("read a; echo got:$a; read b; stty size; exit 3");
    t.key(&event::KeyEvent::from(KeyCode::Char('h')));
    t.paste("i\n");
    until(&mut t, |t| t.text().contains("got:hi")).await;
    t.resize(ratatui::layout::Rect::new(0, 0, 91, 17)).unwrap();
    t.paste("\n");
    until(&mut t, |t| {
        t.text().contains("17 91") && t.exited == Some(3)
    })
    .await;

    // A program that asks where the cursor is waits for the answer.
    let mut t = sh("stty raw -echo; printf 'ab\\033[6n'; dd bs=1 count=6 2>/dev/null | od -c");
    until(&mut t, |t| t.text().contains("1   ;   3   R")).await;
}

#[tokio::test]
async fn heavy_output_arrives_whole_and_closing_ends_only_that_program() {
    let mut other = sh("read x; echo still here");
    let mut t =
        sh("i=0; while [ $i -lt 20000 ]; do echo line $i; i=$((i+1)); done; echo pid:$$; sleep 60");
    until(&mut t, |t| t.text().contains("pid:")).await;
    assert!(t.text().contains("line 19999\npid:"));
    let text = t.text();
    let pid = text.split("pid:").nth(1).unwrap().trim().to_string();
    let alive = || {
        std::process::Command::new("kill")
            .args(["-0", &pid])
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(alive());
    drop(t);
    assert!(!alive());
    other.paste("\n");
    until(&mut other, |t| t.text().contains("still here")).await;
}

#[test]
fn keys_reach_a_terminal_as_bytes_and_only_one_leaves_it() {
    use event::KeyEvent;
    let (none, ctrl, alt) = (KeyModifiers::NONE, KeyModifiers::CONTROL, KeyModifiers::ALT);
    for (code, held, app, want) in [
        (KeyCode::Char('q'), none, false, "q"),
        (KeyCode::Char('é'), none, false, "é"),
        (KeyCode::Char('c'), ctrl, false, "\x03"),
        (KeyCode::Char('j'), ctrl, false, "\n"),
        (KeyCode::Esc, none, false, "\x1b"),
        (KeyCode::Tab, none, false, "\t"),
        (KeyCode::BackTab, KeyModifiers::SHIFT, false, "\x1b[Z"),
        (KeyCode::Enter, alt, false, "\x1b\r"),
        (KeyCode::Backspace, none, false, "\x7f"),
        (KeyCode::Up, none, false, "\x1b[A"),
        (KeyCode::Up, none, true, "\x1bOA"),
        (KeyCode::Left, ctrl, true, "\x1b[1;5D"),
        (KeyCode::Delete, none, false, "\x1b[3~"),
        (KeyCode::F(1), none, false, "\x1bOP"),
        (KeyCode::F(12), none, false, "\x1b[24~"),
    ] {
        let key = KeyEvent::new(code, held);
        assert_eq!(term::encode(&key, app), want.as_bytes(), "{key:?}");
        assert!(!term::leaves(&key));
    }
    // Ctrl+] as terminals with and without the newer keyboard protocol report it.
    for c in [']', '5'] {
        assert!(term::leaves(&KeyEvent::new(KeyCode::Char(c), ctrl)));
        assert!(!term::leaves(&KeyEvent::new(KeyCode::Char(c), none)));
    }
    assert_eq!(
        term::pasted("a\nb\x1b[201~c", true),
        b"\x1b[200~a\rb[201~c\x1b[201~"
    );
}

#[tokio::test]
async fn a_hidden_terminal_keeps_running_beside_a_noisy_one_and_scrolls_back() {
    let mut terms = [
        Some(sh("while :; do echo noise; done")),
        None,
        Some(sh(
            "i=0; while [ $i -lt 300 ]; do echo row $i; i=$((i+1)); done; echo done; sleep 60",
        )),
    ];
    let (mut turn, mut noise) = (0, 0);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !terms[2].as_ref().unwrap().text().contains("done") {
        assert!(Instant::now() < deadline);
        let (i, bytes) = term::output(&mut terms, &mut turn).await;
        noise += usize::from(i == 0);
        terms[i].as_mut().unwrap().show(&bytes);
    }
    assert!(noise > 0);
    let t = terms[2].as_mut().unwrap();
    t.wheel(true, (0, 0));
    assert_eq!(t.back(), 3);
    assert!(!t.text().contains("done") && t.text().contains("row 290"));
    // New output does not move what is being read; typing goes back to the end.
    t.show(b"more\r\n");
    assert_eq!(t.back(), 4);
    t.paste("x");
    assert_eq!(t.back(), 0);
}

/// Own sessions sit at their desk by exact id, everyone else after the kept desks, and a
/// click finds what is drawn there.
#[test]
fn desks_belong_to_sessions_and_can_be_clicked() {
    use office::Hit;
    use ratatui::layout::{Position, Rect};
    let start = SystemTime::now();
    let mut model = Model::new("/repo".into(), start);
    let begin = |model: &mut Model, session: &str| {
        let line = serde_json::json!({"type": "session.started", "provider": "claude-code",
            "session": session, "folder": "/repo", "agent": session.len().to_string(), "ts": 1});
        model.play(&line, start);
    };
    begin(&mut model, "x");
    begin(&mut model, "own");
    let id = |s: &str| {
        let mut all = model.scene.agents.values();
        all.find(|a| &*a.session_id == s).unwrap().agent_id
    };
    let sessions = vec![None, Some("own".to_string()), None, None];
    assert_eq!(term::owner(&model, id("own"), &sessions), Some(1));
    assert_eq!(term::owner(&model, id("x"), &sessions), None);
    for (w, h, pane) in [
        (160, 50, ui::Pane::Beside),
        (140, 40, ui::Pane::Beside),
        (213, 55, ui::Pane::Beside),
        (120, 40, ui::Pane::None),
    ] {
        let area = ui::areas(Rect::new(0, 0, w, h), Tab::Office, 0, pane).office;
        let mut office = office::Office::new();
        office.workers = sessions.clone();
        office.render(&model, area, start, 0);
        assert!(office.drawn(), "{w}x{h}");
        assert_eq!(office.seat(id("own")), Some(1));
        assert!(office.seat(id("x")).unwrap() >= 4, "{w}x{h}");
        let mut found = std::collections::HashSet::new();
        for at in area.positions() {
            match office.hit(area, &model, 0, at) {
                Some(Hit::Desk(i)) => found.insert(format!("desk {i}")),
                Some(Hit::Person(p)) => found.insert(model.name_of(&p)),
                None => continue,
            };
        }
        for want in ["desk 0", "desk 1", "desk 2", "desk 3", "Claude", "Claude 2"] {
            assert!(found.contains(want), "{w}x{h}: {want} in {found:?}");
        }
        assert_eq!(
            office.hit(area, &model, 0, Position::new(w - 1, h - 1)),
            None
        );
        // Idle for long: the outsider goes to the lounge, the own worker stays.
        let before = office.columns(area);
        for tenth in 1..=200 {
            office.render(&model, area, start + Duration::from_millis(tenth * 100), 0);
        }
        let after = office.columns(area);
        assert_eq!(after[&id("own")], before[&id("own")], "{w}x{h}");
        assert_ne!(after[&id("x")], before[&id("x")], "{w}x{h}");
    }
    let nav = Rect::new(0, 1, 160, 1);
    let at = |x| ui::tab_at(nav, Tab::Office, x);
    assert_eq!((at(0), at(12), at(159)), (Some('1'), Some('2'), None));
}

#[test]
fn only_sound_agent_files_are_accepted() {
    let ok = r#"[{"name": "My Agent", "command": "my-agent", "args": ["--tui"]},
        {"name": "Other", "command": "/opt/other"}]"#;
    let programs = agents::parse(ok).unwrap();
    assert_eq!(programs.len(), 2);
    assert_eq!(programs[0].args, ["--tui"]);
    assert!(!programs[0].takes_id && !programs[1].installed());
    for (bad, why) in [
        (r#"{"name": "a"}"#, "list"),
        (r#"[{"name": "a"}]"#, "`command` is missing"),
        (r#"[{"name": "a", "command": "./a"}]"#, "full path"),
        (r#"[{"name": "a", "command": "a", "args": "x"}]"#, "a list"),
        (r#"[{"name": "a", "command": "a", "args": [1]}]"#, "text"),
        (r#"[{"name": "Codex CLI", "command": "a"}]"#, "twice"),
    ] {
        let e = format!("{:#}", agents::parse(bad).unwrap_err());
        assert!(e.contains(why), "{bad}: {e}");
    }
}

/// The launcher shows every program, and a click finds the row it is drawn in.
#[test]
fn the_launcher_starts_what_is_clicked() {
    use ratatui::layout::{Position, Rect};
    let model = Model::new("/repo".into(), SystemTime::now());
    let many = (0..30).map(|i| format!(r#"{{"name": "Agent {i}.", "command": "/no/a{i}"}}"#));
    let text = format!("[{}]", many.collect::<Vec<_>>().join(","));
    for (w, h) in [(60, 18), (120, 40), (213, 55)] {
        for picked in [0, 17, 29] {
            let launcher = agents::Launcher {
                programs: agents::parse(&text).unwrap(),
                picked,
                problem: None,
            };
            let ui = Ui {
                launcher: Some(launcher),
                ..Ui::default()
            };
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            let view = ui::View {
                model: &model,
                ui: &ui,
                mode: Mode::Live,
                title: "repo",
                playback: None,
                cast: None,
                summary: false,
                now: model.started,
                terms: &[],
            };
            term.draw(|f| ui::draw(f, &view, &office::Office::new()))
                .unwrap();
            let shown = term.backend().to_string();
            assert!(shown.contains("Esc closes") && shown.contains("not found"));
            let row = shown
                .lines()
                .position(|l| l.contains(&format!("▸ Agent {picked}.")))
                .unwrap_or_else(|| panic!("{w}x{h} {picked}\n{shown}"));
            let at = |x, y| {
                let screen = Rect::new(0, 0, w, h);
                ui::program_at(screen, ui.launcher.as_ref().unwrap(), Position::new(x, y))
            };
            assert_eq!(at(w / 2, row as u16), Some(picked));
            assert_eq!(at(0, 0), None);
        }
    }
}

/// A program that takes no session id is found by its process, and keeps its desk when it
/// starts another agent itself.
#[tokio::test]
async fn a_desk_finds_its_session_by_process() {
    use pixtuoid_core::source::PidIdentity;
    let program = agents::Program {
        name: "Stand-in".into(),
        command: "/bin/sh".into(),
        args: [
            "-c",
            "sleep 60 & echo one:$!:; sleep 60 & echo two:$!:; wait",
        ]
        .map(String::from)
        .into(),
        takes_id: false,
    };
    let mut t = Term::launch(&program, Path::new("/tmp")).unwrap();
    until(&mut t, |t| t.text().contains("two:")).await;
    let text = t.text();
    let pid = |name: &str| -> i32 {
        let rest = text.split(name).nth(1).unwrap();
        rest.split(':').next().unwrap().parse().unwrap()
    };
    let (one, two) = (pid("one:"), pid("two:"));
    let mut terms = [None, Some(t)];
    let start = SystemTime::now();
    let mut model = Model::new("/repo".into(), start);
    let mut seen = std::collections::HashSet::new();
    let mut arrive = |model: &mut Model, n: u32, session: &str, pid: i32| {
        let line = serde_json::json!({"type": "session.started", "provider": "dsh",
            "session": session, "folder": "/repo", "agent": n.to_string(), "ts": 1});
        model.play(&line, start);
        let mut all = model.scene.agents.values_mut();
        let slot = all.find(|a| &*a.session_id == session).unwrap();
        slot.pid = Some(PidIdentity::new(pid, None));
        term::link(&mut terms, model, &mut seen);
        terms[1].as_ref().unwrap().session.clone()
    };
    let none = arrive(&mut model, 1, "outside", std::process::id() as i32);
    assert!(!term::observed(&model, &none));
    assert_eq!(arrive(&mut model, 2, "own", one), "own");
    assert_eq!(arrive(&mut model, 3, "nested", two), "own");
    // The same process with a new conversation is still the one at the desk.
    assert_eq!(arrive(&mut model, 4, "next", one), "next");
}

#[test]
fn folders_of_one_repository_share_a_board() {
    let dir = tempfile::tempdir().unwrap();
    let (state, repo) = (dir.path().join("state"), dir.path().join("repo"));
    let (sub, nested) = (repo.join("api/src"), repo.join("vendor/lib"));
    for d in [&sub, &nested, &repo.join(".git"), &nested.join(".git")] {
        std::fs::create_dir_all(d).unwrap();
    }
    assert_eq!(board::home(&sub), repo);
    assert_eq!(board::home(&nested), nested);
    let whole = board::path_for(&state, &repo).unwrap();
    assert_eq!(board::paths_for(&state, &repo).unwrap().len(), 1);
    // A board made for the subfolder before is still shown.
    let own = board::path_for(&state, &sub).unwrap();
    assert_eq!(board::paths_for(&state, &sub).unwrap(), [whole, own]);
}

/// Two projects both have a task 1; only the one on the same board counts.
#[test]
fn a_task_waits_only_for_tasks_on_its_own_board() {
    let dir = tempfile::tempdir().unwrap();
    let paths = [dir.path().join("a.json"), dir.path().join("b.json")];
    let act = |path: &Path, tool: &str, args: serde_json::Value| {
        board::call(path, tool, &args).unwrap();
    };
    let first = serde_json::json!({"agent": "a", "text": "first", "task_id": 1});
    let second = serde_json::json!({"agent": "a", "text": "second", "after": [1]});
    for path in &paths {
        act(path, "add_task", first.clone());
    }
    act(&paths[0], "add_task", second);
    let shown = || {
        let now = SystemTime::now();
        let mut model = Model::new("/repo".into(), now);
        model.board = board::read_all(&paths);
        let ui = Ui {
            tab: Tab::Board,
            ..Ui::default()
        };
        let view = ui::View {
            model: &model,
            ui: &ui,
            mode: Mode::Live,
            title: "repo",
            playback: None,
            cast: None,
            summary: false,
            now,
            terms: &[],
        };
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        term.draw(|f| ui::draw(f, &view, &office::Office::new()))
            .unwrap();
        term.backend().to_string()
    };
    let before = shown();
    assert!(before.contains("waits for #01"), "{before}");
    act(&paths[0], "claim_task", first.clone());
    act(&paths[0], "complete_task", first.clone());
    let after = shown();
    assert!(
        after.contains("second") && !after.contains("waits for"),
        "{after}"
    );
}
