//! Mission Control, the board, the replay timeline and the demo summary.
//! Each reads the same `Model`; none keeps state of its own.

use std::time::Duration;

use pixtuoid_core::AgentId;
use pixtuoid_core::state::AgentSlot;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table, TableState, Wrap};
use serde_json::Value;

use crate::art::{Canvas, px};
use crate::labels;
use crate::model::{Entry, Model, Person, busy, clean};
use crate::replay::{MARKS, Track, opens};
use crate::theme::Palette;
use crate::ui::{Mode, View, clock, event_line, feed_lines, fit, panel, state_color};

pub fn tasks(model: &Model) -> &[Value] {
    model.board["tasks"].as_array().map_or(&[], Vec::as_slice)
}

pub fn text(v: &Value) -> String {
    clean(v.as_str().unwrap_or("-"))
}

/// `width` buckets from `from` to `to`; a bucket is lit while a tool call or turn was open.
pub fn track(spans: &[(Duration, bool)], total: Duration, width: usize) -> String {
    let mut busy = false;
    let mut next = 0;
    (0..width)
        .map(|i| {
            let end = total.mul_f64((i + 1) as f64 / width as f64);
            let mut lit = busy;
            while let Some(&(at, on)) = spans.get(next).filter(|s| s.0 <= end) {
                let _ = at;
                busy = on;
                lit |= on;
                next += 1;
            }
            if lit { '█' } else { '░' }
        })
        .collect()
}

/// Open, claimed and completed tasks.
pub fn count(model: &Model) -> [usize; 3] {
    let mut out = [0; 3];
    for t in tasks(model) {
        out[stage(t)] += 1;
    }
    out
}

/// 0 available, 1 in progress, 2 completed.
fn stage(t: &Value) -> usize {
    match t["done"] == true {
        true => 2,
        false => usize::from(t["owner"].is_string()),
    }
}

/// A track as a line: lit parts in `color`, quiet parts as a low rule.
fn track_spans<'a>(track: &str, color: Color, p: Palette) -> Vec<Span<'a>> {
    track
        .chars()
        .map(|c| match c {
            '█' => Span::styled("▆", Style::new().fg(color)),
            _ => Span::styled("▁", Style::new().fg(p.border)),
        })
        .collect()
}

/// One agent's observed work from the start until now, `width` cells wide.
pub fn activity_line<'a>(view: &View, a: &AgentSlot, width: usize, p: Palette) -> Line<'a> {
    let slot = view.model.slot(&view.model.name(a));
    activity_of(view, a.agent_id, slot, width, p)
}

fn activity_of<'a>(view: &View, id: AgentId, slot: usize, width: usize, p: Palette) -> Line<'a> {
    let started = view.model.started;
    let spans: Vec<(Duration, bool)> = view
        .model
        .history
        .iter()
        .filter(|e| e.agent == Some(id))
        .filter_map(|e| Some((e.at.duration_since(started).ok()?, opens(&e.kind)?)))
        .collect();
    let total = view.now.duration_since(started).unwrap_or_default();
    Line::from(track_spans(
        &track(&spans, total, width),
        p.identity(slot),
        p,
    ))
}

/// One headline number: large digits, a quiet label, and what it is made of.
fn metric(
    f: &mut Frame,
    area: Rect,
    n: usize,
    what: &str,
    detail: String,
    color: Color,
    p: Palette,
) {
    f.render_widget(Block::new().style(Style::new().bg(p.surface)), area);
    for y in area.top()..area.bottom() {
        f.buffer_mut()
            .set_string(area.x, y, "▌", Style::new().fg(color).bg(p.surface));
    }
    let digits = n.to_string();
    let w = digits.len() as u16 * 4;
    let top = area.y + (area.height - 3) / 2;
    let mut c = Canvas::new(i32::from(w), 6, px(p.surface));
    c.text(&digits, 0, 1, 1, px(color));
    c.blit(Rect::new(area.x + 3, top, w, 3), f.buffer_mut());
    let words = Rect::new(area.x + 4 + w, top, area.width.saturating_sub(w + 5), 3);
    f.render_widget(
        Paragraph::new(vec![
            Line::styled(
                what.to_string(),
                Style::new().fg(p.muted).add_modifier(Modifier::BOLD),
            ),
            Line::styled(
                fit(&detail, usize::from(words.width)),
                Style::new().fg(p.secondary),
            ),
        ]),
        Rect {
            y: top + 1,
            height: 2,
            ..words
        },
    );
}

pub fn mission(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let model = view.model;
    let mut agents = model.agents();
    let picked = agents.get(view.ui.picked).map(|a| a.agent_id);
    let sort_names = ["joined", "name", "state", "tools"];
    match view.ui.sort % sort_names.len() {
        1 => agents.sort_by_key(|a| model.name(a)),
        2 => agents.sort_by_key(|a| model.status(a).1),
        3 => agents.sort_by_key(|a| std::cmp::Reverse(a.tool_call_count)),
        _ => {}
    }
    let tall = area.height >= 34;
    let each = if tall { 2 } else { 1 };
    // Those who left stay listed, below everyone still here.
    let gone: Vec<&Person> = model
        .people
        .iter()
        .rev()
        .filter(|p| !model.scene.agents.contains_key(&p.id))
        .take(20)
        .collect();
    let table_rows = ((agents.len() + gone.len()).max(1) as u16 * each + 3 + u16::from(tall))
        .min(area.height / 2);
    let [cards, _, table, bottom] = Layout::vertical([
        Constraint::Length(if tall { 5 } else { 3 }),
        Constraint::Length(u16::from(tall)),
        Constraint::Length(table_rows),
        Constraint::Fill(1),
    ])
    .areas(area);

    let states = |word| agents.iter().filter(|a| model.status(a).1 == word).count();
    let (working, between) = (states("WORKING"), states("ACTIVE"));
    let (waiting, idle) = (states("WAITING"), states("IDLE"));
    let wide = area.width >= 140;
    let [open, active, done] = count(model);
    let slots: [Rect; 4] = Layout::horizontal([Constraint::Fill(1); 4])
        .spacing(1)
        .areas(cards);
    let metrics = [
        (
            agents.len(),
            if area.width < 100 {
                "AGENTS"
            } else {
                "AGENTS HERE"
            },
            format!("{} seen since start", model.people.len()),
            p.accent,
        ),
        (
            working + between,
            "WORKING",
            if wide {
                format!("{working} in a call · {between} between calls")
            } else {
                format!("{working} in a call")
            },
            p.working,
        ),
        (
            waiting + idle,
            if area.width < 100 {
                "WAITING"
            } else {
                "WAITING / IDLE"
            },
            if area.width < 120 {
                format!("{waiting} wait · {idle} idle")
            } else {
                format!("{waiting} waiting · {idle} idle")
            },
            p.waiting,
        ),
        (
            open + active + done,
            if area.width < 100 {
                "TASKS"
            } else {
                "SHARED TASKS"
            },
            if area.width < 140 {
                format!("{active} active · {done} done")
            } else {
                format!("{open} open · {active} active · {done} done")
            },
            p.info,
        ),
    ];
    for (slot, (n, what, detail, color)) in slots.into_iter().zip(metrics) {
        metric(f, slot, n, what, detail, color, p);
    }

    // One row per agent, its activity track filling whatever width is left.
    // Tells apart two sessions of one provider; the inspector has it when space is short.
    let folder_w = if table.width >= 130 { 16 } else { 0 };
    let fixed: [u16; 8] = [14, folder_w, 10, 20, 8, 8, 6, 6];
    let used: u16 = fixed.iter().map(|w| w + 1).sum();
    let track_w = usize::from(table.width.saturating_sub(used + 4));
    let muted = Style::new().fg(p.muted);
    let rows = agents.iter().map(|a| {
        let (symbol, word) = model.status(a);
        let color = p.identity(model.slot(&model.name(a)));
        let child = if a.parent_id.is_some() { "└ " } else { "" };
        Row::new([
            Line::styled(
                format!("{child}{}", model.name(a)),
                Style::new().fg(color).add_modifier(Modifier::BOLD),
            ),
            Line::styled(
                fit(
                    &clean(&a.cwd.file_name().unwrap_or_default().to_string_lossy()),
                    usize::from(folder_w),
                ),
                muted,
            ),
            Line::styled(
                format!("{symbol} {word}"),
                Style::new().fg(state_color(word, p)),
            ),
            Line::raw(model.activity(a)),
            Line::raw(clock(
                view.now.duration_since(a.created_at).unwrap_or_default(),
            )),
            Line::raw(clock(busy(a, view.now))),
            Line::raw(a.tool_call_count.to_string()),
            model.task_of(a).map_or_else(
                || Line::styled("—", muted),
                |t| {
                    let id = t["id"].as_u64().unwrap_or(0);
                    Line::styled(format!("#{id:02}"), Style::new().fg(p.waiting))
                },
            ),
            activity_line(view, a, track_w, p),
        ])
        .bottom_margin(each - 1)
    });
    let left = gone.iter().map(|g| {
        let stay = g.left.unwrap_or(view.now).duration_since(g.joined);
        Row::new([
            Line::styled(
                format!("{}{}", if g.child { "└ " } else { "" }, g.name),
                Style::new().fg(p.identity(g.slot)),
            ),
            Line::raw(""),
            Line::raw("◌ LEFT"),
            Line::raw(if g.ended {
                "Session ended"
            } else {
                "Went quiet"
            }),
            Line::raw(clock(stay.unwrap_or_default())),
            Line::raw("—"),
            Line::raw(g.calls.to_string()),
            Line::raw("—"),
            activity_of(view, g.id, g.slot, track_w, p),
        ])
        .style(muted)
        .bottom_margin(each - 1)
    });
    let rows = rows.chain(left);
    let widths = fixed
        .map(Constraint::Length)
        .into_iter()
        .chain([Constraint::Fill(1)]);
    let head = Row::new([
        "Agent",
        "Folder",
        "State",
        "Activity",
        "Session",
        "In calls",
        "Calls",
        "Task",
        "Observed activity since start",
    ])
    .style(muted)
    .bottom_margin(u16::from(tall));
    let mut state =
        TableState::new().with_selected(agents.iter().position(|a| Some(a.agent_id) == picked));
    let title = format!(
        " AGENTS · by {} ",
        sort_names[view.ui.sort % sort_names.len()]
    );
    f.render_stateful_widget(
        Table::new(rows, widths)
            .header(head)
            .row_highlight_style(Style::new().bg(p.elevated))
            .block(panel(title, p)),
        table,
        &mut state,
    );
    if agents.is_empty() {
        let (y, what) = if gone.is_empty() {
            (
                table.y + 2,
                "No agents yet. They appear here when a session starts.",
            )
        } else {
            (
                table.y,
                " No active agents. Previous session activity is below. ",
            )
        };
        let x = table.x + if gone.is_empty() { 2 } else { 24 };
        f.buffer_mut().set_stringn(
            x,
            y,
            what,
            usize::from(table.right().saturating_sub(x + 1)),
            muted,
        );
    }

    let only = picked.filter(|_| view.ui.only_picked);
    let [left, right] = Layout::horizontal([Constraint::Fill(1); 2]).areas(bottom);
    // Tools and pace share the left column when there is height for both.
    let used_tools = tools(model, only);
    let bars = (used_tools.len().max(1) as u16 + 2).max(bottom.height * 2 / 5);
    let [mix, pace] = if bottom.height >= 14 {
        Layout::vertical([
            Constraint::Length(bars.min(bottom.height - 7)),
            Constraint::Fill(1),
        ])
        .areas(left)
    } else {
        [left, Rect::ZERO]
    };
    tool_bars(f, mix, &used_tools, p);
    if pace.height > 0 {
        throughput(f, pace, view, only, p);
    }
    let rows = usize::from(right.height.saturating_sub(2));
    let keep = |e: &Entry| only.is_none_or(|id| e.agent == Some(id));
    let lines = feed_lines(model, rows, view.now, keep, p);
    let title = if only.is_some() {
        " RECENT EVENTS · picked agent only "
    } else {
        " RECENT EVENTS "
    };
    f.render_widget(Paragraph::new(lines).block(panel(title, p)), right);
}

/// Tool calls by tool, most used first.
fn tools(model: &Model, only: Option<AgentId>) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for e in calls(model, only) {
        let tool = labels::tool(e.tool.as_deref().unwrap_or("Unnamed tool"));
        match out.iter_mut().find(|t| t.0 == tool) {
            Some(t) => t.1 += 1,
            None => out.push((tool, 1)),
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

fn calls(model: &Model, only: Option<AgentId>) -> impl Iterator<Item = &Entry> {
    model
        .history
        .iter()
        .filter(move |e| e.kind == "tool.started" && only.is_none_or(|id| e.agent == Some(id)))
}

fn tool_bars(f: &mut Frame, area: Rect, tools: &[(String, usize)], p: Palette) {
    let block = panel(" TOOLS USED ", p);
    let inner = block.inner(area);
    let names = (usize::from(inner.width) * 2 / 5).clamp(13, 24);
    let width = usize::from(inner.width).saturating_sub(names + 7);
    let most = tools.first().map_or(1, |t| t.1);
    let spread = usize::from(inner.height) >= tools.len() * 2;
    let mut lines = Vec::new();
    for (tool, n) in tools {
        // Eighths of a cell, so close counts still differ.
        let eighths = n * width * 8 / most;
        let part = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"][eighths % 8];
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<names$} ", fit(tool, names)),
                Style::new().fg(p.secondary),
            ),
            Span::styled(
                format!("{}{part}", "█".repeat(eighths / 8)),
                Style::new().fg(labels::tool_ink(tool, p)),
            ),
            Span::styled(format!(" {n}"), Style::new().add_modifier(Modifier::BOLD)),
        ]));
        if spread {
            lines.push(Line::raw(""));
        }
    }
    if tools.is_empty() {
        lines.push(Line::styled("No tool calls yet", Style::new().fg(p.muted)));
    }
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// Tool calls started over the session, as columns.
fn throughput(f: &mut Frame, area: Rect, view: &View, only: Option<AgentId>, p: Palette) {
    let total = view
        .now
        .duration_since(view.model.started)
        .unwrap_or_default()
        .max(Duration::from_secs(1));
    let inner = panel("", p).inner(area);
    let columns = usize::from(inner.width / 3).max(1);
    // Whole seconds per column, so a column's meaning can be stated.
    let each = total.as_secs().div_ceil(columns as u64).max(1);
    let mut counts = vec![0usize; columns];
    for e in calls(view.model, only) {
        let at = e.at.duration_since(view.model.started).unwrap_or_default();
        if let Some(n) = counts.get_mut((at.as_secs() / each) as usize) {
            *n += 1;
        }
    }
    let most = counts.iter().copied().max().unwrap_or(0);
    let block = panel(
        format!(
            " TOOL CALLS · {each} s a bar · peak {most} · last {} ",
            clock(total)
        ),
        p,
    );
    f.render_widget(block, area);
    if most == 0 {
        let none = Line::styled("No tool calls yet", Style::new().fg(p.muted));
        return f.render_widget(none, inner);
    }
    // The last row is the time axis.
    let rows = usize::from(inner.height.saturating_sub(1));
    for i in (0..columns.saturating_sub(1)).step_by(5) {
        let at = clock(Duration::from_secs(i as u64 * each));
        f.buffer_mut().set_string(
            inner.x + i as u16 * 3,
            inner.bottom() - 1,
            at,
            Style::new().fg(p.muted),
        );
    }
    let now = (total.as_secs() / each) as usize;
    for (i, n) in counts.iter().enumerate() {
        let eighths = (n * rows * 8).checked_div(most).unwrap_or(0);
        for row in 0..rows {
            let level = eighths.saturating_sub((rows - 1 - row) * 8).min(8);
            let (symbol, color) = match level {
                0 if row + 1 == rows && i <= now => ("▁▁", p.border),
                0 => continue,
                n => (
                    ["▁▁", "▂▂", "▃▃", "▄▄", "▅▅", "▆▆", "▇▇", "██"][n - 1],
                    p.info,
                ),
            };
            let (x, y) = (inner.x + i as u16 * 3, inner.y + row as u16);
            f.buffer_mut()
                .set_string(x, y, symbol, Style::new().fg(color));
        }
    }
}

const STAGES: [&str; 3] = ["AVAILABLE", "IN PROGRESS", "COMPLETED"];

fn stage_color(stage: usize, p: Palette) -> Color {
    [p.info, p.waiting, p.working][stage]
}

/// The board in a few rows, for beside the event feed.
pub fn board_brief(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let [open, active, done] = count(view.model);
    let title = format!(" SHARED BOARD · {open} open · {active} active · {done} done ");
    let block = panel(title, p);
    let inner = block.inner(area);
    let width = usize::from(inner.width);
    let mut found: Vec<&Value> = tasks(view.model).iter().rev().collect();
    // What still needs someone first.
    found.sort_by_key(|t| [1, 0, 2][stage(t)]);
    let mut lines: Vec<Line> = found
        .iter()
        .map(|t| {
            let s = stage(t);
            let who = if s == 0 {
                "open".into()
            } else {
                text(&t["owner"])
            };
            let ink = if s == 0 {
                p.info
            } else {
                p.identity(view.model.slot(&who))
            };
            let title = fit(&text(&t["title"]), width.saturating_sub(18));
            Line::from(vec![
                Span::styled(
                    format!(
                        "{} #{:02} ",
                        ["■", "▣", "✓"][s],
                        t["id"].as_u64().unwrap_or(0)
                    ),
                    Style::new().fg(stage_color(s, p)),
                ),
                Span::raw(format!("{title:<w$} ", w = width.saturating_sub(18))),
                Span::styled(fit(&who, 10), Style::new().fg(ink)),
            ])
        })
        .collect();
    let notices = view.model.board["notices"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    for n in notices.iter().rev() {
        let by = text(&n["by"]);
        let said = fit(
            &text(&n["text"]),
            width.saturating_sub(by.chars().count() + 4),
        );
        lines.push(Line::from(vec![
            Span::styled("▤ ", Style::new().fg(p.muted)),
            Span::styled(
                format!("{by}: "),
                Style::new().fg(p.identity(view.model.slot(&by))),
            ),
            Span::styled(said, Style::new().fg(p.secondary)),
        ]));
    }
    if lines.is_empty() {
        lines.push(Line::styled(
            "Nothing on the board yet",
            Style::new().fg(p.muted),
        ));
    }
    f.render_widget(Paragraph::new(lines).block(block), area);
}

pub fn board(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let model = view.model;
    let below = (area.height * 2 / 5).clamp(6, 18);
    let [columns, notes] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(below)]).areas(area);
    let areas: [Rect; 3] = Layout::horizontal([Constraint::Fill(1); 3]).areas(columns);
    let ago = |v: &Value| {
        Some(v)
            .filter(|v| v.is_u64())
            .and_then(|v| view.now.duration_since(crate::board::time(v)).ok())
            .map_or_else(String::new, |d| format!("{} ago", clock(d)))
    };
    for (column, area) in areas.into_iter().enumerate() {
        let color = stage_color(column, p);
        let mine: Vec<&Value> = tasks(model).iter().filter(|t| stage(t) == column).collect();
        let title = Line::styled(
            format!(" {} · {} ", STAGES[column], mine.len()),
            Style::new().fg(color).add_modifier(Modifier::BOLD),
        );
        let block = panel(title, p);
        let inner = block.inner(area);
        f.render_widget(block, area);
        if mine.is_empty() {
            let none = ["Nothing waiting", "Nothing claimed", "Nothing finished yet"];
            f.render_widget(Line::styled(none[column], Style::new().fg(p.muted)), inner);
        }
        // Cards three rows high, with a row between them.
        for (i, t) in mine.iter().rev().enumerate() {
            let y = inner.y + i as u16 * 4;
            if y + 3 > inner.bottom() {
                break;
            }
            let card = Rect::new(inner.x, y, inner.width, 3);
            let (who, when, verb) = match column {
                0 => (&t["added_by"], &t["at"], "added by"),
                1 => (&t["owner"], &t["claimed_at"], "claimed by"),
                _ => (&t["owner"], &t["done_at"], "done by"),
            };
            let who = text(who);
            let waits = match column {
                0 => t["after"].as_array().into_iter().flatten(),
                _ => None.into_iter().flatten(),
            };
            let waits: Vec<_> = waits.filter_map(Value::as_u64).collect();
            let waits = match waits.is_empty() {
                true => String::new(),
                false => format!("  waits for {}", crate::board::numbers(&waits)),
            };
            let width = usize::from(card.width.saturating_sub(3));
            let bar = || Span::styled("▌ ", Style::new().fg(color));
            let muted = Style::new().fg(p.muted);
            let lines = vec![
                Line::from(vec![
                    bar(),
                    Span::styled(
                        fit(&text(&t["title"]), width),
                        Style::new().add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    bar(),
                    Span::styled(format!("{verb} "), muted),
                    Span::styled(who.clone(), Style::new().fg(p.identity(model.slot(&who)))),
                ]),
                Line::from(vec![
                    bar(),
                    Span::styled(
                        format!("#{:02}", t["id"].as_u64().unwrap_or(0)),
                        Style::new().fg(color),
                    ),
                    Span::styled(waits, Style::new().fg(p.waiting)),
                    Span::styled(format!("  {}", ago(when)), muted),
                ]),
            ];
            let followed = view.ui.task.is_some() && t["id"].as_u64() == view.ui.task;
            let back = if followed { p.border } else { p.surface };
            f.render_widget(Paragraph::new(lines).style(Style::new().bg(back)), card);
        }
    }
    let [notices, history] = Layout::horizontal([Constraint::Fill(1); 2]).areas(notes);
    let posted = model.board["notices"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let mut lines: Vec<Line> = posted
        .iter()
        .rev()
        .map(|n| {
            let by = text(&n["by"]);
            Line::from(vec![
                Span::styled(
                    format!("{by}  "),
                    Style::new().fg(p.identity(model.slot(&by))),
                ),
                Span::raw(text(&n["text"])),
                Span::styled(format!("  {}", ago(&n["at"])), Style::new().fg(p.muted)),
            ])
        })
        .collect();
    if lines.is_empty() {
        lines.push(Line::styled("No notices yet", Style::new().fg(p.muted)));
    }
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(panel(" NOTICES ", p)),
        notices,
    );
    let mut entries = crate::board::events(&model.board);
    entries.sort_by_key(|e| e.at);
    let rows = usize::from(history.height.saturating_sub(2));
    let lines: Vec<Line> = entries[entries.len().saturating_sub(rows)..]
        .iter()
        .map(|e| event_line(&(e.clone(), 1), model, p))
        .collect();
    f.render_widget(Paragraph::new(lines).block(panel(" HISTORY ", p)), history);
}

/// Replay's transport: a ruler, one track per agent, what happened, and the playhead
/// through all of it. Tracks cover the whole recording; what is still to come is dim.
pub fn timeline(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let (Some(play), Some(cast)) = (view.playback, view.cast) else {
        f.render_widget(
            Paragraph::new(
                "Nothing recorded here yet. Watch some agents first, or try `swarm --demo`.",
            )
            .style(Style::new().fg(p.muted))
            .block(panel(" SESSION REPLAY ", p)),
            area,
        );
        return;
    };
    let title = format!(
        " SESSION REPLAY · {} {} / {} · {}x ",
        if play.paused { "❚❚" } else { "▶" },
        clock(play.clock),
        clock(play.total),
        play.speed
    );
    let legend = MARKS
        .map(|(mark, what)| format!(" {mark} {what} "))
        .concat();
    let block = panel(title, p)
        .title_bottom(Line::styled(legend, Style::new().fg(p.muted)).right_aligned());
    let inner = block.inner(area);
    f.render_widget(block, area);
    const NAMES: u16 = 13;
    let width = usize::from(inner.width.saturating_sub(NAMES));
    if width < 10 || inner.height < 3 {
        return;
    }
    let column = |at: Duration| {
        let part = at.as_secs_f64() / play.total.as_secs_f64().max(0.001);
        ((part * width as f64) as usize).min(width - 1)
    };
    let head = column(play.clock);
    let x = inner.x + NAMES;
    let muted = Style::new().fg(p.muted);
    let buf = f.buffer_mut();

    let every = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600, 7200]
        .into_iter()
        .find(|s| column(Duration::from_secs(*s)) >= 8)
        .unwrap_or(14_400);
    for s in (0..=play.total.as_secs()).step_by(every as usize) {
        let at = column(Duration::from_secs(s));
        if at + 5 <= width {
            buf.set_string(x + at as u16, inner.y, clock(Duration::from_secs(s)), muted);
        }
    }

    // The picked agent's track is always in view.
    let picked = view.model.agents().get(view.ui.picked).map(|a| a.agent_id);
    let rows = usize::from(inner.height - 2);
    let chosen = cast.tracks.iter().position(|t| Some(t.person.id) == picked);
    let skip = chosen.unwrap_or(0).saturating_sub(rows - 1);
    for (row, t) in cast.tracks.iter().skip(skip).take(rows).enumerate() {
        let y = inner.y + 1 + row as u16;
        let color = p.identity(t.person.slot);
        let mut name = Style::new().fg(color);
        if skip + row == chosen.unwrap_or(usize::MAX) {
            name = name.bg(p.elevated).add_modifier(Modifier::BOLD);
        }
        buf.set_string(inner.x, y, format!("{:<12}", fit(&t.person.name, 12)), name);
        let Track {
            from, to, calls, ..
        } = t;
        for (i, lit) in track(calls, play.total, width).chars().enumerate() {
            let (symbol, ink) = match lit {
                // Not here yet, or already gone.
                _ if i < column(*from) || i > column(*to) => continue,
                '█' => ("▆", color),
                _ => ("▁", p.muted),
            };
            let ink = if i > head {
                let [r, g, b] = crate::art::mix(px(ink), px(p.background), 0.55);
                Color::Rgb(r, g, b)
            } else {
                ink
            };
            buf.set_string(x + i as u16, y, symbol, Style::new().fg(ink));
        }
    }
    let y = inner.bottom() - 1;
    let hidden = cast.tracks.len().saturating_sub(rows);
    let label = if hidden > 0 {
        format!("board  +{hidden} ↑↓")
    } else {
        "board".into()
    };
    buf.set_string(inner.x, y, fit(&label, 12), muted);
    for (at, mark) in &cast.marks {
        let ink = match mark {
            '✓' => p.working,
            '!' | '◆' => p.waiting,
            '●' => p.secondary,
            _ => p.info,
        };
        buf.set_string(
            x + column(*at) as u16,
            y,
            mark.to_string(),
            Style::new().fg(ink),
        );
    }
    for y in inner.top()..inner.bottom() {
        if let Some(cell) = buf.cell_mut((x + head as u16, y)) {
            cell.set_bg(p.accent);
            if cell.symbol() != " " {
                cell.set_fg(p.deep);
            }
        }
    }
}

/// What the session came to: at the end of the demo, or once everyone has left.
pub fn summary(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let model = view.model;
    let [_, _, done] = count(model);
    let notices = model.board["notices"].as_array().map_or(0, Vec::len);
    let demo = view.mode == Mode::Demo;
    let title = if demo {
        " DEMO COMPLETE "
    } else if model.people.iter().all(|p| p.ended) {
        " SESSION ENDED "
    } else {
        " NO ACTIVE AGENTS "
    };
    let rows = [
        (model.people.len(), "agents took part", p.accent),
        (model.calls() as usize, "tool calls observed", p.info),
        (done, "tasks completed on the board", p.working),
        (notices, "notices on the board", p.waiting),
    ];
    let mut body = vec![Line::raw("")];
    body.extend(rows.map(|(n, what, color)| {
        Line::from(vec![
            Span::styled(
                format!("{n:>6}  "),
                Style::new().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::raw(what),
        ])
    }));
    let muted = Style::new().fg(p.muted);
    body.push(Line::raw(""));
    if demo {
        body.push(Line::styled("Everything here was simulated.", muted).centered());
    } else {
        body.push(Line::styled("All observed agents have left the office.", muted).centered());
    }
    body.push(Line::raw(""));
    let key = |k: &'static str| Span::styled(k, Style::new().fg(p.text).bg(p.elevated));
    body.push(
        Line::from(vec![
            key(" 5 "),
            Span::styled(" replay   ", muted),
            key(" 3 "),
            Span::styled(" collaboration", muted),
            Span::styled(if demo { "   " } else { "" }, muted),
            key(if demo { " r " } else { "" }),
            Span::styled(if demo { " restart" } else { "" }, muted),
        ])
        .centered(),
    );
    f.render_widget(Paragraph::new(body).block(panel(title, p)), area);
}
