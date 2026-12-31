//! swarm: a live view and event log of the coding agents on this machine, or under one folder.
//!
//! Hooks are not authenticated: any process of this user can write to the socket.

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
mod theme;
mod ui;
mod views;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use pixtuoid_core::Transport;
use pixtuoid_core::source::claude_code::ClaudeCodeSource;
use pixtuoid_core::source::hook::HookRouter;
use pixtuoid_core::source::{Source, TaggedReceiver};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use tokio::sync::mpsc;

use model::Model;
use replay::Player;
use ui::{Mode, Tab, Ui};

const SEEK: Duration = Duration::from_secs(5);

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
    let boards = folders
        .iter()
        .map(|f| board::path_for(state, f))
        .collect::<Result<Vec<_>>>()?;
    Ok(replay::load(&text, &shown, &board::read_all(&boards)))
}

fn demo_player() -> Player {
    Player::new(demo::ROOT.into(), demo::script(), SystemTime::now())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1).peekable();
    let serve_board = args.next_if(|a| a == "mcp").is_some();
    let is_demo = args.next_if(|a| a == "--demo").is_some();
    let is_replay = args.next_if(|a| a == "--replay").is_some();
    let folder: Option<PathBuf> = args.next().map(Into::into);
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
    let state = state_dir()?;
    let board_path = board::path_for(&state, &root)?;
    if serve_board {
        return mcp::serve(&board_path);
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
    let result: Result<()> = async {
        let mut office = office::Office::new();
        let mut view = Ui {
            tab: if mode == Mode::Replay { Tab::Replay } else { Tab::Office },
            ..Ui::default()
        };
        let mut last = SystemTime::now();
        // The folder's own board, and those of the folders agents turn up in.
        let mut boards = vec![board_path];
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
                    let Event::Key(key) = pressed else { continue };
                    if key.kind == KeyEventKind::Release {
                        continue;
                    }
                    let tab = view.tab;
                    match key.code {
                        KeyCode::Char('q') => return Ok(()),
                        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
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
            let Some(term) = &mut terminal else { continue };
            if mode == Mode::Live {
                for a in live.scene.agents.values() {
                    let board = board::path_for(&state, &a.cwd)?;
                    if !boards.contains(&board) {
                        boards.push(board);
                    }
                }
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
            let area = ui::areas(term.size()?.into(), view.tab, tracks).office;
            if matches!(view.tab, Tab::Office | Tab::Replay) {
                office.render(shown, area, now, view.picked);
            }
            term.draw(|f| {
                ui::draw(f, &ui::View {
                    model: shown, ui: &view, mode, title: &title, playback, cast, summary, now,
                }, &office)
            })?;
        }
    }
    .await;
    if terminal.is_some() {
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
