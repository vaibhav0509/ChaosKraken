//! A coding agent's own terminal, run and drawn inside swarm.
//!
//! What it shows and what is typed into it stays in memory: nothing here reaches the
//! event log. Its output is parsed, never passed on to the terminal swarm runs in.

use std::io::{Read, Write};
use std::path::Path;
use std::task::Poll;

use anyhow::{Context, Result};
use pixtuoid_core::AgentId;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;
use tokio::sync::mpsc;
use tui_term::vt100::{Callbacks, MouseProtocolEncoding, MouseProtocolMode, Parser, Screen};
use tui_term::widget::{Cursor, PseudoTerminal};

use crate::model::Model;
use crate::theme::Palette;

/// How many sessions swarm runs itself: one for each of the first desks.
pub const WORKERS: usize = 4;
/// Rows kept of what has scrolled away, in memory only.
const HISTORY: usize = 3000;

/// Answers to the questions a program asks its terminal.
#[derive(Default)]
struct Replies(Vec<u8>);

impl Callbacks for Replies {
    fn unhandled_csi(
        &mut self,
        screen: &mut Screen,
        i1: Option<u8>,
        _: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        match (i1, params, c) {
            (None, _, 'c') => self.0.extend(b"\x1b[?62;22c"),
            (None, [[5]], 'n') => self.0.extend(b"\x1b[0n"),
            (None, [[6]], 'n') => {
                let (row, col) = screen.cursor_position();
                self.0
                    .extend(format!("\x1b[{};{}R", row + 1, col + 1).bytes());
            }
            _ => {}
        }
    }

    fn unhandled_osc(&mut self, _: &mut Screen, params: &[&[u8]]) {
        // Which colours are in use: every swarm theme is dark.
        match params {
            [b"10", b"?"] => self.0.extend(b"\x1b]10;rgb:c0c0/caca/f5f5\x1b\\"),
            [b"11", b"?"] => self.0.extend(b"\x1b]11;rgb:1616/1616/1e1e\x1b\\"),
            _ => {}
        }
    }
}

pub struct Term {
    /// The folder it works in, for the title.
    pub folder: String,
    /// The id Claude was given, and reports in its hooks.
    pub session: String,
    /// Set once the program is gone.
    pub exited: Option<u32>,
    parser: Parser<Replies>,
    output: mpsc::Receiver<Vec<u8>>,
    input: std::sync::mpsc::Sender<Vec<u8>>,
    pty: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
}

impl Term {
    pub fn claude(cwd: &Path) -> Result<Self> {
        let mut cmd = CommandBuilder::new("claude");
        let session = uuid()?;
        cmd.args(["--session-id", &session]);
        Self::start(cmd, cwd, session)
            .context("Could not start Claude Code. Is `claude` installed?")
    }

    pub fn start(mut cmd: CommandBuilder, cwd: &Path, session: String) -> Result<Self> {
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        // This is not the terminal swarm runs in, nor a session inside another one.
        for name in ["TERM_PROGRAM", "TERM_PROGRAM_VERSION", "CLAUDECODE"] {
            cmd.env_remove(name);
        }
        let pair = native_pty_system().openpty(PtySize::default())?;
        let (mut reader, mut writer) =
            (pair.master.try_clone_reader()?, pair.master.take_writer()?);
        let child = pair.slave.spawn_command(cmd)?;
        // Bounded: a flood waits in the pty instead of in memory. No byte is dropped.
        let (tx, output) = mpsc::channel(64);
        std::thread::spawn(move || {
            let mut buf = [0; 8192];
            // Read to the very end even when nobody listens any more: macOS lets a program
            // exit only once its output is taken.
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                let _ = tx.blocking_send(buf[..n].to_vec());
            }
        });
        // Its own thread: a program that is busy writing may not read for a while.
        let (input, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            while let Ok(bytes) = rx.recv() {
                if writer.write_all(&bytes).is_err() {
                    break;
                }
            }
        });
        let PtySize { rows, cols, .. } = PtySize::default();
        Ok(Self {
            folder: cwd
                .file_name()
                .unwrap_or(cwd.as_os_str())
                .to_string_lossy()
                .into_owned(),
            session,
            exited: None,
            parser: Parser::new_with_callbacks(rows, cols, HISTORY, Replies::default()),
            output,
            input,
            pty: pair.master,
            child,
        })
    }

    pub fn show(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
        let replies = std::mem::take(&mut self.parser.callbacks_mut().0);
        if !replies.is_empty() {
            self.send(replies);
        }
    }

    pub fn check(&mut self) {
        if self.exited.is_none()
            && let Ok(Some(status)) = self.child.try_wait()
        {
            self.exited = Some(status.exit_code());
        }
    }

    pub fn resize(&mut self, area: Rect) -> Result<()> {
        let (rows, cols) = (area.height.max(1), area.width.max(2));
        if self.parser.screen().size() != (rows, cols) {
            self.parser.screen_mut().set_size(rows, cols);
            self.pty.resize(PtySize {
                rows,
                cols,
                ..PtySize::default()
            })?;
        }
        Ok(())
    }

    /// A closed program takes no input; `exited` says so on screen.
    fn send(&self, bytes: Vec<u8>) {
        let _ = self.input.send(bytes);
    }

    pub fn running(&self) -> bool {
        self.exited.is_none()
    }

    /// Rows scrolled back; 0 is live.
    pub fn back(&self) -> usize {
        self.parser.screen().scrollback()
    }

    /// The wheel at a cell of the terminal. A program that asked for the mouse gets it.
    pub fn wheel(&mut self, up: bool, (x, y): (u16, u16)) {
        let screen = self.parser.screen();
        if screen.mouse_protocol_mode() == MouseProtocolMode::None {
            return self.scroll(up, 3);
        }
        if screen.mouse_protocol_encoding() == MouseProtocolEncoding::Sgr {
            let button = if up { 64 } else { 65 };
            self.send(format!("\x1b[<{button};{};{}M", x + 1, y + 1).into());
        }
    }

    fn scroll(&mut self, up: bool, rows: usize) {
        let back = self.back();
        let to = if up {
            back + rows
        } else {
            back.saturating_sub(rows)
        };
        self.parser.screen_mut().set_scrollback(to);
    }

    pub fn key(&mut self, key: &KeyEvent) {
        let page = usize::from(self.parser.screen().size().0 / 2);
        if key.modifiers == KeyModifiers::SHIFT
            && matches!(key.code, KeyCode::PageUp | KeyCode::PageDown)
        {
            return self.scroll(key.code == KeyCode::PageUp, page);
        }
        self.parser.screen_mut().set_scrollback(0);
        self.send(encode(key, self.parser.screen().application_cursor()));
    }

    pub fn paste(&mut self, text: &str) {
        self.parser.screen_mut().set_scrollback(0);
        self.send(pasted(text, self.parser.screen().bracketed_paste()));
    }

    pub fn paint(&self, area: Rect, buf: &mut Buffer, focused: bool, p: Palette) {
        PseudoTerminal::new(self.parser.screen())
            .cursor(Cursor::default().visibility(focused && self.back() == 0))
            .render(area, buf);
        // The program's default colours are the panel's; its own stay as they are.
        for at in area.positions() {
            let cell = &mut buf[at];
            if cell.bg == Color::Reset {
                cell.bg = p.deep;
            }
            if cell.fg == Color::Reset {
                cell.fg = p.text;
            }
        }
    }

    #[cfg(test)]
    pub async fn poll(&mut self) {
        let wait = std::time::Duration::from_millis(50);
        if let Ok(Some(bytes)) = tokio::time::timeout(wait, self.output.recv()).await {
            self.show(&bytes);
        }
        self.check();
    }

    #[cfg(test)]
    pub fn text(&self) -> String {
        self.parser.screen().contents()
    }
}

/// Only ever ends the program started here: hang up, wait a moment, then kill.
impl Drop for Term {
    fn drop(&mut self) {
        self.check();
        self.output.close();
        if self.exited.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// The next output of any of them, and whose. `turn` moves on, so that nobody who writes
/// without pause keeps the others waiting.
pub async fn output(terms: &mut [Option<Term>], turn: &mut usize) -> (usize, Vec<u8>) {
    std::future::poll_fn(|cx| {
        for n in 0..terms.len() {
            let i = (*turn + n) % terms.len();
            if let Some(t) = &mut terms[i]
                && let Poll::Ready(Some(bytes)) = t.output.poll_recv(cx)
            {
                *turn = i + 1;
                return Poll::Ready((i, bytes));
            }
        }
        Poll::Pending
    })
    .await
}

pub fn sessions(terms: &[Option<Term>]) -> Vec<Option<String>> {
    let id = |t: &Option<Term>| t.as_ref().map(|t| t.session.clone());
    terms.iter().map(id).collect()
}

/// Whose terminal an agent lives in: its own session's or, for a subagent, its parent's.
/// By session id only; an agent started elsewhere has none.
pub fn owner(model: &Model, id: AgentId, sessions: &[Option<String>]) -> Option<usize> {
    let mut a = model.scene.agents.get(&id)?;
    // A bound, because parents are reported and could go round in a circle.
    for _ in 0..8 {
        match a.parent_id.and_then(|p| model.scene.agents.get(&p)) {
            Some(parent) => a = parent,
            None => break,
        }
    }
    sessions
        .iter()
        .position(|s| s.as_deref() == Some(&*a.session_id))
}

/// Ctrl+] gives the keyboard back. Terminals send it as the byte 0x1d, which crossterm
/// reads as Ctrl+5.
pub fn leaves(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char(']' | '5'))
}

/// A key as the bytes a terminal sends for it.
pub fn encode(key: &KeyEvent, app_cursor: bool) -> Vec<u8> {
    let held = |m| key.modifiers.contains(m);
    let (ctrl, alt) = (held(KeyModifiers::CONTROL), held(KeyModifiers::ALT));
    let modifier = 1 + u8::from(held(KeyModifiers::SHIFT)) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let letter = |c: char| match (modifier, app_cursor) {
        (1, true) => format!("\x1bO{c}"),
        (1, false) => format!("\x1b[{c}"),
        _ => format!("\x1b[1;{modifier}{c}"),
    };
    let number = |n: u8| match modifier {
        1 => format!("\x1b[{n}~"),
        _ => format!("\x1b[{n};{modifier}~"),
    };
    let plain = match key.code {
        KeyCode::Up => return letter('A').into(),
        KeyCode::Down => return letter('B').into(),
        KeyCode::Right => return letter('C').into(),
        KeyCode::Left => return letter('D').into(),
        KeyCode::Home => return letter('H').into(),
        KeyCode::End => return letter('F').into(),
        KeyCode::Insert => return number(2).into(),
        KeyCode::Delete => return number(3).into(),
        KeyCode::PageUp => return number(5).into(),
        KeyCode::PageDown => return number(6).into(),
        KeyCode::F(n @ 1..=4) => return format!("\x1bO{}", (b'O' + n) as char).into(),
        KeyCode::F(n @ 5..=12) => {
            return number([15, 17, 18, 19, 20, 21, 23, 24][n as usize - 5]).into();
        }
        KeyCode::BackTab => return b"\x1b[Z".into(),
        KeyCode::Enter => "\r".into(),
        KeyCode::Tab => "\t".into(),
        KeyCode::Esc => "\x1b".into(),
        KeyCode::Backspace => if ctrl { "\x08" } else { "\x7f" }.into(),
        KeyCode::Char(c) if ctrl => match c.to_ascii_lowercase() {
            c @ 'a'..='z' => char::from(c as u8 & 0x1f).to_string(),
            ' ' | '@' | '2' => "\0".into(),
            '[' | '3' => "\x1b".into(),
            '\\' | '4' => "\x1c".into(),
            '^' | '6' => "\x1e".into(),
            '_' | '/' | '-' | '7' => "\x1f".into(),
            c => c.to_string(),
        },
        KeyCode::Char(c) => c.to_string(),
        _ => return Vec::new(),
    };
    if alt { format!("\x1b{plain}") } else { plain }.into()
}

/// Pasted text cannot end its own paste and go on as typed keys.
pub fn pasted(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")).into()
    } else {
        text.into()
    }
}

/// A random (version 4) id, the form `claude --session-id` takes.
fn uuid() -> Result<String> {
    let mut b = [0; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let hex: String = b.iter().map(|b| format!("{b:02x}")).collect();
    Ok([
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ]
    .join("-"))
}
