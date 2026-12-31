//! The screen: header, navigation, the view's body and the key line.

use std::time::{Duration, SystemTime};

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap};

use crate::agents::Launcher;
use crate::art::{Look, px};
use crate::labels;
use crate::model::{Entry, Model, busy, clean, grouped};
use crate::office::Office;
use crate::replay::Cast;
use crate::term::{self, Term};
use crate::theme::Palette;
use crate::{hive, views};

pub const MIN: (u16, u16) = (60, 18);
/// Narrower than this, an agent's terminal takes the whole body.
const SPLIT: u16 = 140;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Office,
    Mission,
    Collaboration,
    Board,
    Replay,
}

impl Tab {
    pub const ALL: [Self; 5] = [
        Self::Office,
        Self::Mission,
        Self::Collaboration,
        Self::Board,
        Self::Replay,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Office => "OFFICE",
            Self::Mission => "MISSION CONTROL",
            Self::Collaboration => "THE HIVE",
            Self::Board => "BOARD",
            Self::Replay => "REPLAY",
        }
    }

    pub fn step(self, by: usize) -> Self {
        Self::ALL[(self as usize + by) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Live,
    Demo,
    Replay,
}

#[derive(Debug, Clone, Copy)]
pub struct Playback {
    pub clock: Duration,
    pub total: Duration,
    pub speed: f64,
    pub paused: bool,
}

/// What the person has chosen. None of it is observed state.
#[derive(Debug, Default)]
pub struct Ui {
    pub tab: Tab,
    pub picked: usize,
    /// Enter: technical details in the inspector, or the inspector itself as an
    /// overlay where it has no room of its own.
    pub inspect: bool,
    pub help: bool,
    /// `p`: the event feed shows nothing newer than this.
    pub feed_held: Option<SystemTime>,
    /// `n`: the task whose path the Hive and the board point out.
    pub task: Option<u64>,
    /// `f`: only the picked agent's events in Mission Control.
    pub only_picked: bool,
    /// `s`: Mission Control sort column.
    pub sort: usize,
    /// Which of swarm's own workers is chosen, from 0.
    pub desk: usize,
    /// `z`: the terminal takes the whole body.
    pub zoom: bool,
    /// The keyboard belongs to the agent's terminal.
    pub typing: bool,
    /// Asking what to start at the chosen desk.
    pub launcher: Option<Launcher>,
    /// What was started last, offered first the next time.
    pub last_program: usize,
    /// Asking whether to end the running agents and quit.
    pub quitting: bool,
    /// Something that went wrong, until the next key.
    pub notice: Option<String>,
}

impl Ui {
    /// Newest task first, then older ones, then none.
    pub fn next_task(&mut self, model: &Model) {
        let ids = views::tasks(model).iter().filter_map(|t| t["id"].as_u64());
        self.task = ids.filter(|id| self.task.is_none_or(|now| *id < now)).max();
    }
}

pub struct View<'a> {
    pub model: &'a Model,
    pub ui: &'a Ui,
    pub mode: Mode,
    pub title: &'a str,
    /// Set when the model is a timeline (demo, replay, or the replay tab).
    pub playback: Option<Playback>,
    /// Everyone in that timeline, from start to end.
    pub cast: Option<&'a Cast>,
    pub summary: bool,
    pub now: SystemTime,
    /// The terminals of swarm's own workers. Empty where it cannot run any.
    pub terms: &'a [Option<Term>],
}

/// Where the chosen worker's terminal goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    None,
    Beside,
    Full,
}

pub struct Areas {
    pub header: Rect,
    pub nav: Rect,
    pub body: Rect,
    pub footer: Rect,
    pub office: Rect,
    pub inspector: Option<Rect>,
    /// Takes the inspector's place, or the whole body in a narrow window.
    pub terminal: Option<Rect>,
    pub feed: Rect,
}

/// The areas for what is on screen now. A full terminal gives way to the office as soon
/// as the keyboard does.
pub fn layout(screen: Rect, ui: &Ui, tracks: usize, terms: &[Option<Term>]) -> Areas {
    let pane = if ui.tab != Tab::Office || terms.iter().all(Option::is_none) {
        Pane::None
    } else if screen.width >= SPLIT && !ui.zoom {
        Pane::Beside
    } else if ui.typing {
        Pane::Full
    } else {
        Pane::None
    };
    areas(screen, ui.tab, tracks, pane)
}

/// Where everything goes. The office takes what is left after the chrome; `tracks` is how
/// many people a replay has.
pub fn areas(screen: Rect, tab: Tab, tracks: usize, pane: Pane) -> Areas {
    let [header, nav, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(screen);
    let pictured = matches!(tab, Tab::Office | Tab::Replay);
    let (left, terminal) = if pane == Pane::Beside {
        let side = Constraint::Percentage(54);
        let [l, t] = Layout::horizontal([Constraint::Fill(1), side]).areas(body);
        (l, Some(t))
    } else if pane == Pane::Full {
        (Rect::ZERO, Some(body))
    } else {
        (body, None)
    };
    let (left, inspector) = if pictured && pane == Pane::None && screen.width >= 100 {
        let side = (screen.width * 28 / 100).clamp(30, 60);
        let [l, i] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(side)]).areas(body);
        (l, Some(i))
    } else {
        (left, None)
    };
    let feed_rows = match tab {
        // Replay has a ruler, one track per agent and the marks instead of the feed.
        Tab::Replay => (tracks.min(9) as u16 + 5).max(7),
        _ => 9,
    };
    // The office needs 20 rows: what is under it gives way first.
    let feed_rows = left
        .height
        .saturating_sub(match screen.height {
            // Too short for the office anyway: the names need a few rows, the tracks the rest.
            ..27 if tab == Tab::Replay => 8,
            ..36 if tab == Tab::Replay => 21,
            36..46 if tab == Tab::Replay => 28,
            ..36 => 22,
            36..46 => 32,
            _ => 33,
        })
        .clamp(4, feed_rows);
    // Beside a terminal the desks matter more than the feed.
    let feed_rows = match pane {
        Pane::Beside if screen.height < 46 => 0,
        Pane::Beside => 5,
        _ => feed_rows,
    };
    let [office, feed] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(feed_rows)]).areas(left);
    Areas {
        header,
        nav,
        body,
        footer,
        office,
        inspector,
        terminal,
        feed,
    }
}

/// What a bordered panel leaves for its content.
pub fn inside(area: Rect) -> Rect {
    Block::bordered().inner(area)
}

fn terminal(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let (desk, focused) = (view.ui.desk, view.ui.typing);
    let color = if focused { p.accent } else { p.border };
    let term = view.terms[desk].as_ref();
    let (state, tone) = match term {
        None => (" ○ FREE ".into(), p.muted),
        Some(t) => match (t.exited, t.back()) {
            (Some(code), _) => (format!(" ○ EXITED {code} · Enter closes "), p.muted),
            (_, 1..) => (format!(" ↑ {} LINES BACK ", t.back()), p.waiting),
            _ if focused => (" ● FOCUSED ".into(), p.working),
            _ if !term::observed(view.model, &t.session) => {
                (" ● RUNNING · activity unavailable ".into(), p.muted)
            }
            _ => (" ● RUNNING · w to type ".into(), p.muted),
        },
    };
    let folder = term.map_or(String::new(), |t| format!("· {} ", clean(&t.folder)));
    let name = term.map_or(String::new(), |t| format!("· {} ", t.name.to_uppercase()));
    let title = format!(" WORKER {} {name}{folder}", desk + 1);
    let title = Line::styled(title, Style::new().fg(color).add_modifier(Modifier::BOLD));
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color))
        .style(Style::new().bg(p.deep))
        .title(title)
        .title(Line::styled(state, Style::new().fg(tone)).right_aligned());
    f.render_widget(block, area);
    let inner = inside(area);
    if let Some(term) = term {
        term.paint(inner, f.buffer_mut(), focused, p);
    } else {
        let middle = Rect {
            y: inner.y + inner.height / 2,
            height: 1,
            ..inner
        };
        let text = Line::raw("+ Press w or click here to start an agent").centered();
        f.render_widget(text.style(Style::new().fg(p.secondary)), middle);
    }
}

pub fn panel<'a>(title: impl Into<Line<'a>>, p: Palette) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(p.border))
        .title(title)
        .title_style(Style::new().fg(p.accent).add_modifier(Modifier::BOLD))
        .padding(Padding::horizontal(1))
        .style(Style::new().fg(p.text).bg(p.background))
}

/// The colour of a state word.
pub fn state_color(word: &str, p: Palette) -> Color {
    match word {
        "WORKING" | "ACTIVE" => p.working,
        "WAITING" => p.waiting,
        _ => p.muted,
    }
}

/// Shortens to `width` cells, with an ellipsis when something was cut.
pub fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let kept: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{kept}…")
}

pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Time since the model's start, or "earlier".
pub fn stamp(at: SystemTime, model: &Model) -> String {
    at.duration_since(model.started)
        .map_or_else(|_| "earlier".to_string(), clock)
}

/// An entry as one row: time since the start, who, what, and how many times in a row.
pub fn event_line<'a>((e, n): &(Entry, usize), model: &Model, p: Palette) -> Line<'a> {
    let (mark, color) = match e.kind.as_str() {
        "approval.requested" => ("!", p.waiting),
        "board.complete_task" => ("✓", p.working),
        kind if kind.starts_with("board.") => ("◆", p.info),
        "tool.started" => ("▸", p.secondary),
        _ => ("·", p.muted),
    };
    let mut line = vec![
        Span::styled(
            format!("{:>7}  ", stamp(e.at, model)),
            Style::new().fg(p.muted),
        ),
        Span::styled(
            format!("{:<10} ", fit(&e.who, 10)),
            Style::new().fg(p.identity(model.slot(&e.who))),
        ),
        Span::styled(format!("{mark} "), Style::new().fg(color)),
        Span::styled(e.what.clone(), Style::new().fg(color)),
    ];
    if *n > 1 {
        line.push(Span::styled(format!(" × {n}"), Style::new().fg(p.muted)));
    }
    Line::from(line)
}

/// The last `rows` lines of the feed, repeats folded.
pub fn feed_lines<'a>(
    model: &Model,
    rows: usize,
    until: SystemTime,
    keep: impl Fn(&Entry) -> bool,
    p: Palette,
) -> Vec<Line<'a>> {
    let mut entries = model.feed(400, until);
    entries.retain(keep);
    let entries = grouped(entries);
    entries[entries.len().saturating_sub(rows)..]
        .iter()
        .map(|e| event_line(e, model, p))
        .collect()
}

fn header(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let agents = view.model.scene.agents.len();
    let (mode, color) = match view.mode {
        Mode::Live if view.playback.is_some() => ("◆ REPLAY", p.info),
        Mode::Demo => ("◆ DEMO · SIMULATED", p.accent),
        Mode::Replay => ("◆ REPLAY", p.info),
        Mode::Live if agents == 0 && !view.model.people.is_empty() => {
            ("○ NO ACTIVE AGENTS", p.muted)
        }
        Mode::Live if agents == 0 => ("○ WAITING FOR AGENTS", p.muted),
        Mode::Live => ("● LIVE", p.working),
    };
    let age = view
        .now
        .duration_since(view.model.started)
        .unwrap_or_default();
    let noun = if agents == 1 { "agent" } else { "agents" };
    let bold = Modifier::BOLD;
    let sessions = term::sessions(view.terms);
    let calling = view.model.agents().into_iter().find_map(|a| {
        let waits = view.model.status(a).1 == "WAITING";
        waits.then(|| term::owner(view.model, a.agent_id, &sessions))?
    });
    let calling = calling.map_or(String::new(), |i| {
        format!("! Worker {} needs you   ", i + 1)
    });
    let own = view.terms.iter().flatten().filter(|t| t.running()).count();
    let own = match own {
        0 => String::new(),
        n => format!("{n}/{} workers   ", view.terms.len()),
    };
    let right = Line::from(vec![
        Span::styled(calling, Style::new().fg(p.waiting).add_modifier(bold)),
        Span::styled(own, Style::new().fg(p.secondary)),
        Span::styled(mode, Style::new().fg(color).add_modifier(bold)),
        Span::styled(
            format!("   {agents} {noun}   "),
            Style::new().fg(p.secondary),
        ),
        Span::styled(
            format!("{} ", clock(age)),
            Style::new().fg(p.text).add_modifier(bold),
        ),
    ]);
    let width = (right.width() as u16).min(area.width);
    let [left, right_area] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(width)]).areas(area);
    f.render_widget(Block::new().style(Style::new().bg(p.deep)), area);
    f.render_widget(
        Line::from(vec![
            Span::styled(" ◆ CHAOS", Style::new().fg(p.text).add_modifier(bold)),
            Span::styled("KRAKEN", Style::new().fg(p.accent).add_modifier(bold)),
            Span::styled("  ╱  ", Style::new().fg(p.border)),
            Span::styled(clean(view.title), Style::new().fg(p.secondary)),
        ]),
        left,
    );
    f.render_widget(right, right_area);
}

/// The key and title of each view, as wide as the row allows.
fn tabs(width: u16, tab: Tab) -> [(String, String); 5] {
    let mut n = 0;
    Tab::ALL.map(|t| {
        n += 1;
        let title = if width >= 72 || t == tab {
            format!(" {} ", t.title())
        } else {
            " ".into()
        };
        (format!(" {n}"), title)
    })
}

/// The number of the view whose title is at column `x`.
pub fn tab_at(area: Rect, tab: Tab, x: u16) -> Option<char> {
    let mut end = area.x;
    ('1'..)
        .zip(tabs(area.width, tab))
        .find_map(|(n, (key, title))| {
            end += (key.len() + title.len() + 1) as u16;
            (x < end).then_some(n)
        })
}

fn nav(f: &mut Frame, area: Rect, tab: Tab, p: Palette) {
    let titles = Tab::ALL.into_iter().zip(tabs(area.width, tab));
    let spans = titles.flat_map(|(t, (key, title))| {
        let (ink, name) = if t == tab {
            let on = Style::new()
                .fg(p.deep)
                .bg(p.accent)
                .add_modifier(Modifier::BOLD);
            (on, on)
        } else {
            (Style::new().fg(p.secondary), Style::new().fg(p.muted))
        };
        [
            Span::styled(key, ink),
            Span::styled(title, name),
            Span::raw(" "),
        ]
    });
    f.render_widget(
        Line::from_iter(spans).style(Style::new().bg(p.surface)),
        area,
    );
}

fn footer(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let keys: &[(&str, &str)] = match view.ui.tab {
        _ if view.ui.typing => &[(
            "Ctrl+]",
            "back to the office · all other keys go to the agent",
        )],
        Tab::Office => &[
            ("←→", "desk"),
            ("w", "work"),
            ("z", "full"),
            ("Tab", "view"),
            ("↑↓", "agent"),
            ("Enter", "details"),
            ("p", "hold feed"),
            ("t", "theme"),
            ("?", "help"),
            ("q", "quit"),
        ],
        Tab::Mission => &[
            ("Tab", "view"),
            ("↑↓", "agent"),
            ("s", "sort"),
            ("f", "filter"),
            ("t", "theme"),
            ("?", "help"),
            ("q", "quit"),
        ],
        Tab::Replay => &[
            ("Space", "play"),
            ("←→", "seek"),
            (",.", "event"),
            ("+-", "speed"),
            ("r", "restart"),
            ("↑↓", "agent"),
            ("Tab", "view"),
            ("?", "help"),
            ("q", "quit"),
        ],
        _ => &[
            ("Tab", "view"),
            ("↑↓", "agent"),
            ("n", "follow a task"),
            ("t", "theme"),
            ("?", "help"),
            ("q", "quit"),
        ],
    };
    // Narrow: drop the least needed, so help and quit always show.
    let narrow = area.width < 90;
    let keys = keys.iter().filter(|k| {
        !narrow || !matches!(k.1, "hold feed" | "theme" | "agent" | "restart" | "details")
    });
    let spans = keys.flat_map(|(key, what)| {
        [
            Span::styled(format!(" {key} "), Style::new().fg(p.text).bg(p.elevated)),
            Span::styled(format!(" {what}  "), Style::new().fg(p.muted)),
        ]
    });
    f.render_widget(Line::from_iter(spans).style(Style::new().bg(p.deep)), area);
}

/// `text` as a quiet section heading with a rule after it.
fn heading<'a>(text: &str, width: usize, p: Palette) -> Line<'a> {
    let rule = "─".repeat(width.saturating_sub(text.chars().count() + 1));
    Line::from(vec![
        Span::styled(format!("{text} "), Style::new().fg(p.muted)),
        Span::styled(rule, Style::new().fg(p.elevated)),
    ])
}

/// `details` adds folder and session id.
fn inspector(f: &mut Frame, area: Rect, view: &View, p: Palette, details: bool) {
    let model = view.model;
    let block = panel(" AGENT INSPECTOR ", p);
    let inner = block.inner(area);
    let agents = model.agents();
    f.render_widget(block, area);
    let Some(a) = agents.get(view.ui.picked) else {
        f.render_widget(
            Paragraph::new(if model.people.is_empty() {
                "\nNobody here yet.\n\nStart a new agent session,\nor try `swarm --demo`."
            } else {
                "\nEveryone has left.\n\nMission Control lists who was\nhere; Replay plays it back."
            })
            .style(Style::new().fg(p.muted)),
            inner,
        );
        return;
    };
    let name = model.name(a);
    let slot = model.slot(&name);
    let identity = p.identity(slot);
    let (symbol, word) = model.status(a);
    let since = |t| view.now.duration_since(t).unwrap_or_default();
    let muted = Style::new().fg(p.muted);
    let bold = Style::new().add_modifier(Modifier::BOLD);

    // Who: portrait beside name, state and what they are doing.
    let roomy = inner.height >= 26;
    let (pw, ph) = match (roomy, inner.width >= 32) {
        (true, true) => (14, 7),
        (true, false) => (12, 7),
        _ => (12, 5),
    };
    let [_, top, rest] = Layout::vertical([
        Constraint::Length(u16::from(roomy)),
        Constraint::Length(ph),
        Constraint::Fill(1),
    ])
    .areas(inner);
    let [face, facts] =
        Layout::horizontal([Constraint::Length(pw + 2), Constraint::Fill(1)]).areas(top);
    Look::of(slot, &a.source, &p)
        .portrait(i32::from(pw), i32::from(ph) * 2, px(p.surface))
        .blit(face, f.buffer_mut());
    let provider = format!(
        "{} {}{}",
        labels::provider_mark(&a.source),
        clean(&labels::provider(&a.source)),
        if a.parent_id.is_some() && facts.width >= 24 {
            " · subagent"
        } else {
            ""
        }
    );
    let mut who = vec![
        Line::styled(name.clone(), bold.fg(identity)),
        Line::styled(fit(&provider, usize::from(facts.width)), muted),
        Line::styled(format!("{symbol} {word}"), bold.fg(state_color(word, p))),
        Line::raw(""),
        Line::styled(model.activity(a), Style::new().fg(p.text)),
        Line::styled(format!("for {}", clock(since(a.state_started_at))), muted),
    ];
    if !roomy {
        who.remove(3);
    }
    f.render_widget(Paragraph::new(who), facts);

    let width = usize::from(rest.width);
    let mut lines = Vec::new();
    let gap = |lines: &mut Vec<Line>| {
        if roomy {
            lines.push(Line::raw(""));
        }
    };
    gap(&mut lines);
    lines.push(heading("SESSION", width, p));
    let share = busy(a, view.now).as_secs_f64() / since(a.created_at).as_secs_f64().max(0.001);
    lines.push(Line::from(vec![
        Span::styled(clock(since(a.created_at)), bold),
        Span::styled(if width >= 36 { " here   " } else { "  " }, muted),
        Span::styled(a.tool_call_count.to_string(), bold),
        Span::styled(if width >= 36 { " calls   " } else { " calls  " }, muted),
        Span::styled(format!("{:.0}%", share.min(1.0) * 100.0), bold),
        Span::styled(" in calls", muted),
    ]));
    if roomy {
        gap(&mut lines);
        lines.push(heading("ACTIVITY", width, p));
        lines.push(views::activity_line(view, a, width, p));
    }
    gap(&mut lines);
    lines.push(heading("CURRENT TASK", width, p));
    lines.push(model.task_of(a).map_or_else(
        || Line::styled("No claimed task", muted),
        |t| {
            let title = clean(t["title"].as_str().unwrap_or(""));
            Line::from(vec![
                Span::styled(
                    format!("#{:02} ", t["id"].as_u64().unwrap_or(0)),
                    Style::new().fg(p.waiting),
                ),
                Span::raw(fit(&title, width.saturating_sub(4))),
            ])
        },
    ));
    gap(&mut lines);
    lines.push(heading("SHARED BOARD", width, p));
    let events = crate::board::events(&model.board);
    let did = |kind: &str| {
        let kind = format!("board.{kind}");
        events
            .iter()
            .filter(|e| e.kind == kind && e.who.eq_ignore_ascii_case(&name))
            .count()
    };
    let counts = [
        (did("publish_notice"), "notices"),
        (did("add_task"), "added"),
        (did("claim_task"), "claimed"),
        (did("complete_task"), "done"),
    ];
    lines.push(if counts.iter().all(|c| c.0 == 0) {
        Line::styled("Nothing shared yet", muted)
    } else {
        Line::from_iter(counts.iter().filter(|c| c.0 > 0).flat_map(|(n, what)| {
            [
                Span::styled(n.to_string(), bold),
                Span::styled(format!(" {what}  "), muted),
            ]
        }))
    });
    // What those were, where there is room.
    if rest.height >= 34 {
        let mut mine: Vec<&Entry> = events
            .iter()
            .filter(|e| e.who.eq_ignore_ascii_case(&name))
            .collect();
        mine.sort_by_key(|e| e.at);
        for e in &mine[mine.len().saturating_sub(4)..] {
            let w = width.saturating_sub(8);
            lines.push(Line::from(vec![
                Span::styled("◆ ", Style::new().fg(p.info)),
                Span::styled(
                    format!("{:<w$}", fit(&e.what, w.saturating_sub(1))),
                    Style::new().fg(p.secondary),
                ),
                Span::styled(format!("{:>5}", stamp(e.at, model)), muted),
            ]));
        }
    }
    if details {
        gap(&mut lines);
        lines.push(heading("SESSION DETAILS", width, p));
        // The one place that shows names as the tools and the provider spell them.
        let tool = model
            .history
            .iter()
            .rev()
            .find_map(|e| e.tool.as_deref().filter(|_| e.agent == Some(a.agent_id)));
        for (what, value) in [
            ("folder ", a.cwd.to_string_lossy()),
            ("session", (&*a.session_id).into()),
            ("source ", (&*a.source).into()),
            ("tool   ", tool.unwrap_or("-").into()),
        ] {
            lines.push(Line::from(vec![
                Span::styled(format!("{what} "), muted),
                Span::styled(
                    fit(&clean(&value), width.saturating_sub(8)),
                    Style::new().fg(p.secondary),
                ),
            ]));
        }
    }
    gap(&mut lines);
    lines.push(heading("RECENT ACTIVITY", width, p));
    let hint = usize::from(!details && roomy) * 2;
    let room = usize::from(rest.height).saturating_sub(lines.len() + hint);
    let mut recent: Vec<Entry> = model
        .history
        .iter()
        .rev()
        .filter(|e| e.agent == Some(a.agent_id) && e.kind != "tool.completed")
        .take(100)
        .cloned()
        .collect();
    recent.reverse();
    let recent = grouped(recent);
    for (i, (e, n)) in recent.iter().rev().take(room.min(14)).enumerate() {
        let current = i == 0 && word == "WORKING";
        let (mark, color) = match e.kind.as_str() {
            "approval.requested" => ("!", p.waiting),
            "tool.started" if current => ("●", p.working),
            "tool.started" => ("✓", p.muted),
            _ => ("·", p.muted),
        };
        let what = if *n > 1 {
            format!("{} × {n}", e.what)
        } else {
            e.what.clone()
        };
        let ink = if current { p.text } else { p.secondary };
        lines.push(Line::from(vec![
            Span::styled(format!("{mark} "), Style::new().fg(color)),
            Span::styled(
                format!(
                    "{:<w$}",
                    fit(&what, width.saturating_sub(9)),
                    w = width.saturating_sub(8)
                ),
                Style::new().fg(ink),
            ),
            Span::styled(format!("{:>5}", stamp(e.at, model)), muted),
        ]));
    }
    f.render_widget(Paragraph::new(lines), rest);
    if hint > 0 && rest.height > 0 {
        let last = Rect {
            y: rest.bottom() - 1,
            height: 1,
            ..rest
        };
        f.render_widget(
            Line::from(vec![
                Span::styled(" Enter ", Style::new().fg(p.text).bg(p.elevated)),
                Span::styled(" session details", muted),
            ]),
            last,
        );
    }
}

fn feed(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    // A wide feed would be half empty: the board shares the row.
    let (area, side) = if area.width >= 110 {
        let [a, b] = Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(area);
        (a, Some(b))
    } else {
        (area, None)
    };
    let held = view.ui.feed_held;
    let rows = usize::from(area.height.saturating_sub(2));
    let until = held.unwrap_or(view.now);
    let lines = feed_lines(view.model, rows, until, |_| true, p);
    let title = if held.is_some() {
        " EVENTS · held "
    } else {
        " EVENTS "
    };
    f.render_widget(Paragraph::new(lines).block(panel(title, p)), area);
    if let Some(side) = side {
        views::board_brief(f, side, view, p);
    }
}

/// The office as text, for terminals too small to draw it.
fn compact(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let lines: Vec<Line> = view
        .model
        .agents()
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let (symbol, word) = view.model.status(a);
            let slot = view.model.slot(&view.model.name(a));
            let mut style = Style::new().fg(p.identity(slot));
            if i == view.ui.picked {
                style = style.add_modifier(Modifier::REVERSED);
            }
            Line::from(vec![
                Span::styled(format!(" {:<12}", view.model.name(a)), style),
                Span::styled(format!(" {symbol} "), Style::new().fg(state_color(word, p))),
                Span::raw(view.model.activity(a)),
            ])
        })
        .collect();
    let title = " OFFICE · enlarge the terminal for the pixel office ";
    f.render_widget(Paragraph::new(lines).block(panel(title, p)), area);
}

fn middle(area: Rect, w: u16, h: u16) -> Rect {
    let (w, h) = (w.min(area.width), h.min(area.height));
    Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    )
}

fn overlay(f: &mut Frame, area: Rect, w: u16, h: u16) -> Rect {
    let rect = middle(area, w, h);
    f.render_widget(Clear, rect);
    rect
}

/// The launcher's box, its rows of programs, and the first program shown.
fn launcher_areas(screen: Rect, launcher: &Launcher) -> (Rect, Rect, usize) {
    let n = launcher.programs.len() as u16;
    // Around the rows: border, a blank line, the note (two rows) and the keys.
    let outer = middle(screen, 62, n.saturating_add(7));
    let rows = Rect {
        x: outer.x + 2,
        y: outer.y + 1,
        width: outer.width.saturating_sub(4),
        height: n.min(outer.height.saturating_sub(7)),
    };
    let first = (launcher.picked + 1).saturating_sub(rows.height.into());
    (outer, rows, first)
}

/// The program in the launcher at a cell of the screen.
pub fn program_at(screen: Rect, launcher: &Launcher, at: Position) -> Option<usize> {
    let (_, rows, first) = launcher_areas(screen, launcher);
    rows.contains(at)
        .then(|| first + usize::from(at.y - rows.y))
}

fn launch(f: &mut Frame, launcher: &Launcher, desk: usize, p: Palette) {
    let (outer, rows, first) = launcher_areas(f.area(), launcher);
    f.render_widget(Clear, outer);
    let title = format!(" START AT DESK {} ", desk + 1);
    f.render_widget(panel(title, p), outer);
    let shown = launcher.programs.iter().enumerate().skip(first);
    let lines = shown.take(rows.height.into()).map(|(i, program)| {
        let (mark, ink) = if i == launcher.picked {
            ("▸ ", p.accent)
        } else {
            ("  ", p.text)
        };
        let (state, tone) = if program.installed() {
            (clean(&program.command), p.muted)
        } else {
            ("not found".into(), p.waiting)
        };
        Line::from(vec![
            Span::styled(
                format!("{mark}{:<24} ", fit(&program.name, 24)),
                Style::new().fg(ink),
            ),
            Span::styled(fit(&state, 30), Style::new().fg(tone)),
        ])
    });
    f.render_widget(Paragraph::new(lines.collect::<Vec<_>>()), rows);
    let below = Rect {
        y: rows.bottom() + 1,
        height: 4,
        ..rows
    };
    let (note, tone) = match &launcher.problem {
        Some(problem) => (clean(problem), p.error),
        None => (
            "Add your own in ~/.config/swarm/agents.json".to_string(),
            p.muted,
        ),
    };
    let [note_area, keys] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(1)]).areas(below);
    let note = Paragraph::new(note).wrap(Wrap { trim: true });
    f.render_widget(note.style(Style::new().fg(tone)), note_area);
    let text = "↑↓ choose   Enter or click starts   Esc closes";
    f.render_widget(Line::styled(text, Style::new().fg(p.secondary)), keys);
}

pub fn draw(f: &mut Frame, view: &View, office: &Office) {
    let p = office.palette();
    let screen = f.area();
    f.render_widget(
        Block::new().style(Style::new().fg(p.text).bg(p.background)),
        screen,
    );
    if screen.width < MIN.0 || screen.height < MIN.1 {
        // Still useful: who is doing what, as text.
        let mut lines = vec![Line::styled(
            format!("ChaosKraken needs {}×{}", MIN.0, MIN.1),
            Style::new().fg(p.error),
        )];
        lines.extend(view.model.agents().iter().map(|a| {
            Line::raw(format!(
                "{} {} {}",
                view.model.status(a).0,
                view.model.name(a),
                view.model.activity(a)
            ))
        }));
        f.render_widget(Paragraph::new(lines), screen);
        return;
    }
    let tracks = view.cast.map_or(0, |c| c.tracks.len());
    let a = layout(screen, view.ui, tracks, view.terms);
    header(f, a.header, view, p);
    nav(f, a.nav, view.ui.tab, p);
    footer(f, a.footer, view, p);
    match view.ui.tab {
        Tab::Office if a.office.is_empty() => {}
        Tab::Office | Tab::Replay => {
            if !office.drawn() {
                compact(f, a.office, view, p);
            }
            office.paint(a.office, f.buffer_mut());
            office.paint_labels(a.office, f.buffer_mut(), view.model, view.ui.picked);
            if let Some(side) = a.inspector {
                inspector(f, side, view, p, view.ui.inspect);
            }
            if a.feed.is_empty() {
            } else if view.ui.tab == Tab::Office {
                feed(f, a.feed, view, p);
            } else {
                views::timeline(f, a.feed, view, p);
            }
        }
        Tab::Mission => views::mission(f, a.body, view, p),
        Tab::Collaboration => hive::hive(f, a.body, view, p),
        Tab::Board => views::board(f, a.body, view, p),
    }
    if let Some(area) = a.terminal {
        terminal(f, area, view, p);
    }
    if view.ui.inspect && a.inspector.is_none() && !view.ui.typing {
        let rect = overlay(f, a.body, 44, 28);
        inspector(f, rect, view, p, true);
    }
    // Everyone gone after a real session is not the same as nobody ever here.
    let over = view.ui.tab == Tab::Office
        && view.terms.iter().all(Option::is_none)
        && view.model.scene.agents.is_empty()
        && !view.model.people.is_empty();
    if view.summary || over {
        let side = Rect {
            // The demo's people are in the lounge by now: keep it in sight.
            width: if view.summary {
                a.office.width * 3 / 5
            } else {
                a.office.width
            },
            ..a.office
        };
        let rect = overlay(f, side, 52, 12);
        views::summary(f, rect, view, p);
    }
    if view.ui.help {
        let text = [
            ("click", "a desk to start an agent, an agent to see it"),
            ("← →", "choose one of the four desks"),
            ("w", "start an agent there, or type in its terminal"),
            ("z", "terminal on the whole screen, or beside"),
            ("wheel", "scroll a terminal back, also ⇧PgUp ⇧PgDn"),
            ("Ctrl+]", "from the terminal back to the office"),
            ("Tab ⇧Tab", "next / previous view"),
            ("1-5", "jump to a view"),
            ("↑ ↓", "pick an agent"),
            ("Enter", "agent details (Esc closes)"),
            ("t", "change theme"),
            ("m", "still office, no decoration"),
            ("p", "hold the event feed"),
            ("s  f", "sort / filter Mission Control"),
            ("n", "follow a task in the Hive and Board"),
            ("Space", "play / pause a timeline"),
            ("← →", "seek 5 s"),
            (",  .", "previous / next event"),
            ("+  -", "speed 0.5x to 8x"),
            ("r", "restart the demo or replay"),
            ("q", "quit"),
        ]
        .map(|(key, what)| {
            Line::from(vec![
                Span::styled(format!("{key:<10}"), Style::new().fg(p.accent)),
                Span::raw(what),
            ])
        });
        let rect = overlay(f, screen, 54, text.len() as u16 + 2);
        let text = text.to_vec();
        f.render_widget(Paragraph::new(text).block(panel(" KEYS ", p)), rect);
    }
    if let Some(launcher) = &view.ui.launcher {
        launch(f, launcher, view.ui.desk, p);
    }
    let ask = if view.ui.quitting {
        let n = view.terms.iter().flatten().filter(|t| t.running()).count();
        let what = if n == 1 { "session is" } else { "sessions are" };
        Some((
            " QUIT CHAOSKRAKEN ",
            format!(
                "{n} {what} still running here. Quitting ends what ChaosKraken started; agents started elsewhere are not touched.\n\ny  end and quit      any other key  stay"
            ),
        ))
    } else {
        view.ui.notice.clone().map(|n| (" NOT STARTED ", n))
    };
    if let Some((title, text)) = ask {
        let rect = overlay(f, screen, 58, 8);
        let text = Paragraph::new(text).wrap(Wrap { trim: true });
        f.render_widget(text.block(panel(title, p)), rect);
    }
}
