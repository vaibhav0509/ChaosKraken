//! ChaosKraken, run as `swarm`, `kraken` or `chaoskraken`: a live view and event log of the coding agents on this machine, or under one folder.
//!
//! Hooks are not authenticated: any process of this user can write to the socket.

mod agents;
mod art;
mod board;
mod demo;
mod hive;
mod labels;
mod mcp;
mod model;
mod office;
mod record;
mod replay;
mod term;
mod theme;
mod ui;
mod views;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use pixtuoid_core::Transport;
use pixtuoid_core::source::claude_code::ClaudeCodeSource;
use pixtuoid_core::source::hook::HookRouter;
use pixtuoid_core::source::{Source, TaggedReceiver};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::Position;
use tokio::sync::mpsc;

use model::Model;
use replay::Player;
use term::Term;
use ui::{Mode, Tab, Ui};

const SEEK: Duration = Duration::from_secs(5);
/// An agent's output is drawn at most this often.
const FRAME: Duration = Duration::from_millis(16);

/// Subscribes to whoever owns the socket; owns it if nobody does.
/// shortcut: hooks only, no transcript watchers, add them when a provider without hooks matters.
fn listen(socket: PathBuf) -> (tokio::task::JoinHandle<Result<()>>, TaggedReceiver) {
    let (tx, rx) = mpsc::channel(256);
    (tokio::spawn(Box::new(HookRouter::new(socket)).run(tx)), rx)
}

/// A live event into the model, and into the log. Returns the logged line.
fn take(
    model: &mut Model,
    log: &record::Log,
    transport: Transport,
    event: pixtuoid_core::AgentEvent,
) -> Result<Option<String>> {
    let Some(line) = model.take(transport, event, SystemTime::now()) else {
        return Ok(None);
    };
    log.write(&line).context("writing the event log")?;
    Ok(Some(line.to_string()))
}

/// Puts the keyboard in the chosen worker's terminal, or asks what to start at a free desk.
fn work(view: &mut Ui, terms: &[Option<Term>]) {
    view.tab = Tab::Office;
    view.typing = terms[view.desk].is_some();
    if !view.typing {
        view.launcher = Some(agents::launcher(view.last_program));
    }
}

/// Starts what the launcher has picked at the chosen desk.
fn start(view: &mut Ui, terms: &mut [Option<Term>], folder: &Path) {
    let Some(launcher) = view.launcher.take() else {
        return;
    };
    match Term::launch(&launcher.programs[launcher.picked], folder) {
        Ok(t) => {
            terms[view.desk] = Some(t);
            view.last_program = launcher.picked;
            view.typing = true;
        }
        Err(e) => view.notice = Some(format!("{e:#}")),
    }
}

/// `$XDG_STATE_HOME/swarm`, default `~/.local/state/swarm`.
fn state_dir() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .context("HOME is not set")?;
    let dir = base.join("swarm");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Terminal input on its own thread, so a key is handled the moment it is pressed.
fn keys() -> mpsc::UnboundedReceiver<Event> {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        while let Ok(input) = event::read() {
            if tx.send(input).is_err() {
                break;
            }
        }
    });
    rx
}

/// The recording under `root` and the boards of its folders, if there is any.
fn recording(state: &Path, root: &Path) -> Result<replay::Timeline> {
    let text = record::read(state);
    let shown = root.to_string_lossy();
    let mut folders = replay::folders(&text, &shown);
    folders.insert(root.to_path_buf());
    let mut boards = Vec::new();
    for folder in &folders {
        boards.extend(board::paths_for(state, folder)?);
    }
    boards.sort();
    boards.dedup();
    Ok(replay::load(&text, &shown, &board::read_all(&boards)))
}

fn demo_player() -> Player {
    Player::new(demo::ROOT.into(), demo::script(), SystemTime::now())
}

#[tokio::main(flavor = "current_thread")]
pub async fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1).peekable();
    let serve_board = args.next_if(|a| a == "mcp").is_some();
    let is_demo = args.next_if(|a| a == "--demo").is_some();
    let is_replay = args.next_if(|a| a == "--replay").is_some();
    let folder: Option<PathBuf> = args.next().map(Into::into);
    let named = folder.is_some();
    // Plain `swarm` shows every agent on this machine; a board always belongs to a folder.
    let everywhere = folder.is_none() && !serve_board;
    let root = match folder {
        Some(folder) => folder,
        None if everywhere => PathBuf::from("/"),
        None => std::env::current_dir()?,
    };
    let root = root
        .canonicalize()
        .with_context(|| format!("no such folder: {}", root.display()))?;
    // Where swarm starts agents: the folder it shows, or the one it was run from.
    let workplace = if everywhere {
        std::env::current_dir()?
    } else {
        root.clone()
    };
    let state = state_dir()?;
    if serve_board {
        // A folder given by name is taken at its word.
        let folder = if named { &root } else { board::home(&root) };
        return mcp::serve(&board::path_for(&state, folder)?);
    }
    let log = record::Log::open(&state, &root)?;
    let mode = match (is_demo, is_replay) {
        (true, _) => Mode::Demo,
        (_, true) => Mode::Replay,
        _ => Mode::Live,
    };
    // The timeline on screen: the demo, a replay, or (live) the replay tab's.
    let mut player = match mode {
        Mode::Demo => Some(demo_player()),
        Mode::Replay => {
            let lines = recording(&state, &root)?;
            anyhow::ensure!(
                !lines.is_empty(),
                "no recorded events for {}",
                root.display()
            );
            Some(Player::new(root.clone(), lines, SystemTime::now()))
        }
        Mode::Live => None,
    };
    let title = if is_demo {
        "demo".to_string()
    } else if everywhere {
        "all folders".to_string()
    } else {
        root.file_name()
            .unwrap_or(root.as_os_str())
            .to_string_lossy()
            .into_owned()
    };
    let mut live = Model::new(root.clone(), SystemTime::now());
    // Only a live view takes the socket: a channel nothing sends on stands in.
    let (_quiet, silent) = mpsc::channel(1);
    let (router, mut rx) = if mode == Mode::Live {
        let (router, rx) = listen(ClaudeCodeSource::default_socket_path());
        (Some(router), rx)
    } else {
        (None, silent)
    };
    let mut tick = tokio::time::interval(Duration::from_millis(66));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // Piped output prints the log lines instead of drawing.
    let mut terminal = std::io::stdout().is_terminal().then(ratatui::init);
    let mut input = terminal.is_some().then(keys);
    if terminal.is_some() {
        execute!(std::io::stdout(), EnableBracketedPaste)?;
        // Clicks only do something where there are desks to click.
        if mode == Mode::Live {
            execute!(std::io::stdout(), EnableMouseCapture)?;
        }
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = execute!(
                std::io::stdout(),
                DisableBracketedPaste,
                DisableMouseCapture
            );
            hook(info);
        }));
    }
    let result: Result<()> = async {
        let mut office = office::Office::new();
        let mut view = Ui {
            tab: if mode == Mode::Replay { Tab::Replay } else { Tab::Office },
            ..Ui::default()
        };
        let mut last = SystemTime::now();
        // Dropped with this block, however it ends: the programs in them end too.
        let mut terms: Vec<Option<Term>> = Vec::new();
        if mode == Mode::Live {
            terms.resize_with(term::WORKERS, || None);
        }
        let mut turn = 0;
        let mut seen = std::collections::HashSet::new();
        let mut drawn = Instant::now();
        // The folder's own board, and those of the folders agents turn up in.
        let mut boards = board::paths_for(&state, &root)?;
        loop {
            tokio::select! {
                got = rx.recv() => {
                    let Some((transport, event)) = got else { return Ok(()) };
                    if let Some(line) = take(&mut live, &log, transport, event)?
                        && terminal.is_none()
                    {
                        println!("{line}");
                    }
                    continue;
                }
                Some(pressed) = async { input.as_mut()?.recv().await } => {
                    let key = match pressed {
                        Event::Key(key) if key.kind != KeyEventKind::Release => key,
                        Event::Paste(text) => {
                            if view.typing && let Some(t) = &mut terms[view.desk] {
                                t.paste(&text);
                            }
                            continue;
                        }
                        Event::Mouse(m) => {
                            let Some(screen) = &terminal else { continue };
                            let at = Position::new(m.column, m.row);
                            if let Some(launcher) = &mut view.launcher {
                                if m.kind == MouseEventKind::Down(MouseButton::Left) {
                                    match ui::program_at(screen.size()?.into(), launcher, at) {
                                        Some(i) => {
                                            launcher.picked = i;
                                            start(&mut view, &mut terms, &workplace);
                                        }
                                        None => view.launcher = None,
                                    }
                                }
                                continue;
                            }
                            let areas = ui::layout(screen.size()?.into(), &view, 0, &terms);
                            let pane = areas.terminal.filter(|a| a.contains(at));
                            match m.kind {
                                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                                    if let (Some(pane), Some(t)) = (pane, &mut terms[view.desk]) {
                                        let inner = ui::inside(pane);
                                        let cell = (
                                            at.x.saturating_sub(inner.x).min(inner.width.saturating_sub(1)),
                                            at.y.saturating_sub(inner.y).min(inner.height.saturating_sub(1)),
                                        );
                                        t.wheel(m.kind == MouseEventKind::ScrollUp, cell);
                                    }
                                    continue;
                                }
                                MouseEventKind::Down(MouseButton::Left) => {}
                                _ => continue,
                            }
                            // A click beside a question or message only closes it.
                            if view.quitting || view.help || view.notice.is_some() {
                                (view.quitting, view.help, view.notice) = (false, false, None);
                                continue;
                            }
                            view.typing = false;
                            if pane.is_some() {
                                work(&mut view, &terms);
                                continue;
                            }
                            if areas.nav.contains(at) {
                                let Some(n) = ui::tab_at(areas.nav, view.tab, at.x) else { continue };
                                KeyEvent::from(KeyCode::Char(n))
                            } else {
                                if view.tab != Tab::Office {
                                    continue;
                                }
                                view.inspect = false;
                                match office.hit(areas.office, &live, view.picked, at) {
                                    Some(office::Hit::Desk(i)) => {
                                        view.desk = i;
                                        work(&mut view, &terms);
                                    }
                                    Some(office::Hit::Person(id)) => {
                                        let agents = live.agents();
                                        view.picked = agents.iter().position(|a| a.agent_id == id).unwrap_or(0);
                                        if let Some(i) = term::owner(&live, id, &term::sessions(&terms)) {
                                            view.desk = i;
                                            work(&mut view, &terms);
                                        } else {
                                            // Where the inspector has no room it opens on top.
                                            view.inspect = areas.inspector.is_none();
                                        }
                                    }
                                    None => {}
                                }
                                continue;
                            }
                        }
                        _ => continue,
                    };
                    if let Some(launcher) = &mut view.launcher {
                        let n = launcher.programs.len();
                        match key.code {
                            KeyCode::Up => launcher.picked = (launcher.picked + n - 1) % n,
                            KeyCode::Down => launcher.picked = (launcher.picked + 1) % n,
                            KeyCode::Enter => start(&mut view, &mut terms, &workplace),
                            _ => view.launcher = None,
                        }
                        continue;
                    }
                    if view.typing && let Some(t) = &mut terms[view.desk] {
                        if term::leaves(&key) {
                            view.typing = false;
                        } else if t.running() {
                            t.key(&key);
                        } else if key.code == KeyCode::Enter {
                            terms[view.desk] = None;
                            view.typing = false;
                        }
                        continue;
                    }
                    if std::mem::take(&mut view.quitting) {
                        if key.code == KeyCode::Char('y') {
                            return Ok(());
                        }
                        continue;
                    }
                    view.notice = None;
                    let quits = key.code == KeyCode::Char('q')
                        || key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
                    if quits {
                        if !terms.iter().flatten().any(Term::running) {
                            return Ok(());
                        }
                        view.quitting = true;
                        continue;
                    }
                    let tab = view.tab;
                    match key.code {
                        KeyCode::Char('w') if mode == Mode::Live => {
                            work(&mut view, &terms);
                        }
                        KeyCode::Char('z') if mode == Mode::Live => {
                            view.zoom = !view.zoom;
                            if view.zoom && terms[view.desk].is_some() {
                                work(&mut view, &terms);
                            }
                        }
                        KeyCode::Left if mode == Mode::Live && tab == Tab::Office => {
                            view.desk = (view.desk + term::WORKERS - 1) % term::WORKERS;
                        }
                        KeyCode::Right if mode == Mode::Live && tab == Tab::Office => {
                            view.desk = (view.desk + 1) % term::WORKERS;
                        }
                        KeyCode::Esc => (view.help, view.inspect) = (false, false),
                        KeyCode::Char('?') => view.help = !view.help,
                        KeyCode::Enter => view.inspect = !view.inspect,
                        KeyCode::Up => view.picked = view.picked.saturating_sub(1),
                        KeyCode::Down => view.picked += 1,
                        KeyCode::Tab => view.tab = tab.step(1),
                        KeyCode::BackTab => view.tab = tab.step(Tab::ALL.len() - 1),
                        KeyCode::Char(c @ '1'..='5') => view.tab = Tab::ALL[c as usize - '1' as usize],
                        KeyCode::Char('t') => office.next_theme(),
                        KeyCode::Char('m') => office.still = !office.still,
                        KeyCode::Char('s') => view.sort += 1,
                        KeyCode::Char('f') => view.only_picked = !view.only_picked,
                        KeyCode::Char('n') => {
                            let shown = player.as_ref().map_or(&live, |p| &p.model);
                            view.next_task(shown);
                        }
                        KeyCode::Char('p') => {
                            let shown = player.as_ref().map_or(&live, |p| &p.model);
                            view.feed_held = match view.feed_held {
                                Some(_) => None,
                                None => Some(shown.now),
                            };
                        }
                        code => {
                            if let Some(p) = &mut player {
                                let before = p.clock;
                                match code {
                                    KeyCode::Char(' ') => p.paused = !p.paused,
                                    KeyCode::Left => p.seek(p.clock.saturating_sub(SEEK)),
                                    KeyCode::Right => p.seek(p.clock + SEEK),
                                    KeyCode::Char('.') => p.jump(true),
                                    KeyCode::Char(',') => p.jump(false),
                                    KeyCode::Char('+' | '=') => p.faster(true),
                                    KeyCode::Char('-') => p.faster(false),
                                    KeyCode::Char('r') => p.seek(Duration::ZERO),
                                    _ => {}
                                }
                                // A jump moves people; start the office over.
                                if p.clock != before {
                                    office.reset();
                                }
                            }
                        }
                    }
                    // Live mode plays a recording only while its tab is open.
                    if mode == Mode::Live && view.tab != tab && (view.tab == Tab::Replay || tab == Tab::Replay) {
                        player = (view.tab == Tab::Replay)
                            .then(|| recording(&state, &root))
                            .transpose()?
                            .filter(|lines| !lines.is_empty())
                            .map(|lines| Player::new(root.clone(), lines, SystemTime::now()));
                        office.reset();
                    }
                }
                (i, bytes) = term::output(&mut terms, &mut turn) => {
                    if let Some(t) = &mut terms[i] {
                        t.show(&bytes);
                    }
                    if drawn.elapsed() < FRAME {
                        continue;
                    }
                }
                _ = tick.tick() => {}
            }
            let wall = SystemTime::now();
            let elapsed = wall.duration_since(last).unwrap_or_default();
            last = wall;
            live.tick(wall);
            if let Some(p) = &mut player {
                p.advance(elapsed);
                // The demo runs as a loop.
                if mode == Mode::Demo && !p.paused && p.clock >= p.total {
                    p.seek(Duration::ZERO);
                    office.reset();
                }
            }
            let Some(screen) = &mut terminal else { continue };
            if mode == Mode::Live {
                for a in live.scene.agents.values() {
                    for board in board::paths_for(&state, &a.cwd)? {
                        if !boards.contains(&board) {
                            boards.push(board);
                        }
                    }
                }
                term::link(&mut terms, &live, &mut seen);
                let board = board::read_all(&boards);
                if board != live.board {
                    live.board = board;
                    live.link();
                }
            }
            let playback = player.as_ref().map(|p| ui::Playback {
                clock: p.clock,
                total: p.total,
                speed: p.speed(),
                paused: p.paused,
            });
            let summary = mode == Mode::Demo
                && view.tab == Tab::Office
                && playback.is_some_and(|p| p.clock >= demo::SUMMARY_AT);
            let (shown, cast, now) = match &mut player {
                Some(p) => {
                    let now = p.now();
                    let (model, cast) = p.split();
                    (model, Some(cast), now)
                }
                None => (&mut live, None, wall),
            };
            view.picked = view.picked.min(shown.scene.agents.len().saturating_sub(1));
            let tracks = cast.map_or(0, |c| c.tracks.len());
            let areas = ui::layout(screen.size()?.into(), &view, tracks, &terms);
            terms.iter_mut().flatten().for_each(Term::check);
            // A hidden terminal keeps the size it had.
            if let (Some(area), Some(t)) = (areas.terminal, terms.get_mut(view.desk).and_then(Option::as_mut)) {
                t.resize(ui::inside(area))?;
            }
            // A replay's people are not the ones at these desks.
            office.workers = if playback.is_none() { term::sessions(&terms) } else { Vec::new() };
            let name = |t: &Option<Term>| t.as_ref().map_or(String::new(), |t| t.name.clone());
            office.names = terms.iter().map(name).collect();
            office.desk = view.desk;
            if matches!(view.tab, Tab::Office | Tab::Replay) && !areas.office.is_empty() {
                office.render(shown, areas.office, now, view.picked);
            }
            drawn = Instant::now();
            screen.draw(|f| {
                ui::draw(f, &ui::View {
                    model: shown, ui: &view, mode, title: &title, playback, cast, summary, now,
                    terms: &terms,
                }, &office)
            })?;
        }
    }
    .await;
    if terminal.is_some() {
        let _ = execute!(
            std::io::stdout(),
            DisableBracketedPaste,
            DisableMouseCapture
        );
        ratatui::restore();
    }
    // The channel only closes on its own when the router failed: report why.
    if let Some(router) = router.filter(|r| r.is_finished()) {
        router.await??;
    }
    result
}

#[cfg(test)]
mod tests;
