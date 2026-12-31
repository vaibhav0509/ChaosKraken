//! The Hive: agents around the shared board, joined only by what was observed.

use std::time::SystemTime;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use serde_json::Value;

use crate::art::{Look, mix, px};
use crate::model::{Entry, Model, clean};
use crate::theme::Palette;
use crate::ui::{View, fit, panel, stamp, state_color};
use crate::views::{count, tasks, text};

/// A pulse crosses the wire in this long; the wire then fades over `FADE`.
const PULSE: f32 = 2.4;
const FADE: f32 = 14.0;
const BOARD: (u16, u16) = (28, 8);

/// One observed relationship: a board action, a task changing hands, or a spawn.
struct Link {
    from: String,
    /// `None`: with the shared board.
    to: Option<String>,
    label: String,
    kind: String,
    at: SystemTime,
}

fn links(model: &Model) -> Vec<Link> {
    let mut out: Vec<Link> = crate::board::events(&model.board)
        .into_iter()
        .map(
            |Entry {
                 who,
                 what,
                 at,
                 kind,
                 ..
             }| Link {
                from: who,
                to: None,
                label: what,
                kind,
                at,
            },
        )
        .collect();
    // A claim on someone else's task is a handover between the two.
    for t in tasks(model) {
        let (by, owner) = (text(&t["added_by"]), text(&t["owner"]));
        if t["owner"].is_string() && by != owner {
            out.push(Link {
                label: format!("#{:02} handed to {owner}", t["id"].as_u64().unwrap_or(0)),
                from: by,
                to: Some(owner),
                kind: "handover".into(),
                at: crate::board::time(&t["claimed_at"]),
            });
        }
    }
    for child in model.scene.agents.values() {
        if let Some(parent) = child.parent_id.and_then(|id| model.scene.agents.get(&id)) {
            out.push(Link {
                from: model.name(parent),
                to: Some(model.name(child)),
                label: format!("Spawned {}", model.name(child)),
                kind: "spawn".into(),
                at: child.created_at,
            });
        }
    }
    out.sort_by_key(|l| l.at);
    out
}

/// The task being followed.
fn followed<'a>(view: &View<'a>) -> Option<&'a Value> {
    let id = view.ui.task?;
    tasks(view.model).iter().find(|t| t["id"] == id)
}

/// Whether `name` added or owns the task being followed.
fn follows(view: &View, name: &str) -> bool {
    followed(view).is_some_and(|t| {
        ["added_by", "owner"]
            .iter()
            .any(|k| t[k].as_str().is_some_and(|who| same(&clean(who), name)))
    })
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Everyone to show, each on a side: a subagent stays on its parent's.
fn sides(model: &Model, links: &[Link]) -> [Vec<String>; 2] {
    let mut out: [Vec<String>; 2] = Default::default();
    let mut names: Vec<String> = model.agents().iter().map(|a| model.name(a)).collect();
    // Names only the board knows come last.
    for name in links.iter().filter(|l| l.to.is_none()).map(|l| &l.from) {
        if !names.iter().any(|n| same(n, name)) {
            names.push(name.clone());
        }
    }
    for name in names {
        let parent = links
            .iter()
            .find_map(|l| (l.kind == "spawn" && l.to.as_deref() == Some(&name)).then_some(&l.from));
        let beside = parent
            .and_then(|p| (0..2).find_map(|s| Some((s, out[s].iter().position(|n| n == p)?))));
        match beside {
            Some((side, at)) => out[side].insert(at + 1, name),
            None => {
                let side = usize::from(out[1].len() < out[0].len());
                out[side].push(name);
            }
        }
    }
    out
}

/// A path of cells drawn with box lines: `points` are its corners.
fn cells(points: &[(u16, u16)]) -> Vec<(u16, u16)> {
    let mut out = vec![points[0]];
    for pair in points.windows(2) {
        let (mut x, mut y) = pair[0];
        while (x, y) != pair[1] {
            x = x.saturating_add_signed((pair[1].0 as i16 - x as i16).signum());
            y = y.saturating_add_signed((pair[1].1 as i16 - y as i16).signum());
            out.push((x, y));
        }
    }
    out
}

fn wire(buf: &mut Buffer, path: &[(u16, u16)], dotted: bool, style: Style) {
    for (i, &(x, y)) in path.iter().enumerate() {
        let before = if i == 0 { None } else { path.get(i - 1) };
        let after = path.get(i + 1);
        let links = |dx: i32, dy: i32| {
            let near = (i32::from(x) + dx, i32::from(y) + dy);
            [before, after]
                .into_iter()
                .flatten()
                .any(|&(a, b)| (i32::from(a), i32::from(b)) == near)
        };
        let symbol = match (links(-1, 0), links(1, 0), links(0, -1), links(0, 1)) {
            (true, _, true, _) => "╯",
            (true, _, _, true) => "╮",
            (_, true, true, _) => "╰",
            (_, true, _, true) => "╭",
            (_, _, true, _) | (_, _, _, true) => {
                if dotted {
                    "┊"
                } else {
                    "│"
                }
            }
            _ => {
                if dotted {
                    "┄"
                } else {
                    "─"
                }
            }
        };
        buf.set_string(x, y, symbol, style);
    }
}

fn blend(a: Color, b: Color, t: f32) -> Color {
    let [r, g, b] = mix(px(a), px(b), t);
    Color::Rgb(r, g, b)
}

pub fn hive(f: &mut Frame, area: Rect, view: &View, p: Palette) {
    let model = view.model;
    let links = links(model);
    let [graph, side] = if area.width >= 150 {
        Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(area.width * 28 / 100),
        ])
        .areas(area)
    } else {
        let feed = (area.height / 4).clamp(6, 12);
        Layout::vertical([Constraint::Fill(1), Constraint::Length(feed)]).areas(area)
    };
    network(f, graph, view, &links, p);
    feed(f, side, view, &links, p);
}

fn network(f: &mut Frame, area: Rect, view: &View, links: &[Link], p: Palette) {
    let model = view.model;
    let block = panel(" THE HIVE ", p);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let age = |at: SystemTime| {
        view.now
            .duration_since(at)
            .unwrap_or_default()
            .as_secs_f32()
    };
    let sides = sides(model, links);
    let legend = Rect {
        y: inner.bottom() - 1,
        height: 1,
        ..inner
    };
    let key = |mark: &'static str, what: &'static str, color| {
        [
            Span::styled(mark, Style::new().fg(color)),
            Span::styled(format!(" {what}    "), Style::new().fg(p.muted)),
        ]
    };
    f.render_widget(
        Line::from_iter(
            [
                key("━▶", "just now", p.accent),
                key("──", "earlier", p.border),
                key("┄┄", "nothing shared yet", p.border),
                key("├▶", "spawned", p.secondary),
            ]
            .into_iter()
            .flatten(),
        )
        .centered(),
        legend,
    );
    let space = Rect {
        height: inner.height.saturating_sub(2),
        ..inner
    };
    let big = space.height >= 34 && space.width >= 130;
    let (node_w, node_h) = if big { (36, 8) } else { (30, 6) };
    let node_w = node_w.min((space.width.saturating_sub(BOARD.0 + 12)) / 2);
    if node_w < 14 || space.height < BOARD.1 {
        return names_only(f, space, model, p);
    }
    // Keep wires a readable length on very wide terminals.
    // Two columns each side are for lines from parents to subagents.
    let lane = ((space.width - 4 - BOARD.0 - node_w * 2) / 2).min(34);
    let across = node_w * 2 + BOARD.0 + lane * 2;
    let left = space.x + (space.width - across) / 2;
    let board = Rect::new(
        left + node_w + lane,
        space.y + (space.height - BOARD.1) / 2,
        BOARD.0,
        BOARD.1,
    );
    let fits = usize::from(space.height / node_h).min(usize::from(BOARD.1 - 2));
    let mut hidden = 0;
    for (s, names) in sides.iter().enumerate() {
        let shown = names.len().min(fits);
        hidden += names.len() - shown;
        if shown == 0 {
            continue;
        }
        let free = space.height - shown as u16 * node_h;
        let gap = (free / (shown as u16 + 1)).min(node_h * 2);
        let used = shown as u16 * node_h + (shown as u16 - 1) * gap;
        let top = space.y + (space.height - used) / 2;
        let x = if s == 0 { left } else { board.right() + lane };
        let nodes: Vec<Rect> = (0..shown as u16)
            .map(|i| Rect::new(x, top + i * (node_h + gap), node_w, node_h))
            .collect();
        for (i, (name, node)) in names.iter().zip(&nodes).enumerate() {
            let color = p.identity(model.slot(name));
            let last = links
                .iter()
                .rev()
                .find(|l| l.to.is_none() && same(&l.from, name));
            // Out of the node's middle, along its own lane, into its own row of the board.
            let (y, by) = (
                node.y + node_h / 2 - 1,
                board.y + 1 + ((i as u16 * 2 + 1) * (BOARD.1 - 2)) / (shown as u16 * 2),
            );
            let outer = (shown - 1).abs_diff(i * 2) as u16;
            let bend = lane / 2 + outer.min(lane / 4) / 2;
            let (from, turn, to) = if s == 0 {
                (node.right(), node.right() + bend, board.x - 1)
            } else {
                (node.x - 1, node.x - 1 - bend, board.right())
            };
            let path = cells(&[(from, y), (turn, y), (turn, by), (to, by)]);
            let buf = f.buffer_mut();
            let Some(last) = last else {
                wire(buf, &path, true, Style::new().fg(p.elevated));
                node_card(f, *node, view, name, links, p);
                continue;
            };
            let old = age(last.at);
            let ink = if follows(view, name) {
                p.waiting
            } else {
                blend(color, p.border, ((old - PULSE) / FADE).clamp(0.0, 1.0))
            };
            wire(buf, &path, false, Style::new().fg(ink));
            // A claim takes work off the board; everything else puts something on it.
            let takes = last.kind == "board.claim_task";
            let (tip, arrow) = match (takes, s) {
                (true, 0) => (path[0], "◀"),
                (true, _) => (path[0], "▶"),
                (_, 0) => (path[path.len() - 1], "▶"),
                _ => (path[path.len() - 1], "◀"),
            };
            buf.set_string(tip.0, tip.1, arrow, Style::new().fg(ink));
            // The label sits on the longer straight part, beside the node.
            let room = usize::from(from.abs_diff(turn)).saturating_sub(1);
            let short = last
                .label
                .replace(" task", "")
                .replace("Posted a notice", "Notice");
            if room >= 11 {
                let label = fit(&short, room);
                let lx = if s == 0 {
                    from + 1
                } else {
                    from - label.chars().count() as u16
                };
                // The words stay readable after the wire has faded.
                let ink = blend(color, p.muted, ((old - PULSE) / FADE).clamp(0.0, 1.0));
                buf.set_string(lx, y - 1, label, Style::new().fg(ink));
            }
            if old < PULSE {
                let along = (old / PULSE * path.len() as f32) as usize;
                for (behind, symbol) in [(0, "●"), (1, "•"), (2, "·")] {
                    let Some(at) = along.checked_sub(behind) else {
                        continue;
                    };
                    let at = if takes {
                        path.len().checked_sub(at + 1)
                    } else {
                        Some(at)
                    };
                    if let Some(&(x, y)) = at.and_then(|i| path.get(i)) {
                        buf.set_string(x, y, symbol, Style::new().fg(p.text));
                    }
                }
            }
            node_card(f, *node, view, name, links, p);
        }
        // Spawns: a bracket down the outer side, from parent to child.
        for link in links.iter().filter(|l| l.kind == "spawn") {
            let find = |n: &str| {
                names
                    .iter()
                    .take(shown)
                    .position(|x| x == n)
                    .map(|i| nodes[i])
            };
            let (Some(a), Some(b)) = (find(&link.from), link.to.as_deref().and_then(find)) else {
                continue;
            };
            // Down the outer edge and in to each child, clear of the cards between.
            if a.bottom() < b.y {
                let (from, to) = (a.y + node_h / 2, b.y + node_h / 2);
                let (edge, near, tip) = if s == 0 {
                    (a.x - 2, a.x - 1, "▶")
                } else {
                    (a.right() + 1, a.right(), "◀")
                };
                let path = cells(&[(near, from), (edge, from), (edge, to), (near, to)]);
                let style = Style::new().fg(p.secondary);
                let buf = f.buffer_mut();
                wire(buf, &path, false, style);
                buf.set_string(near, to, tip, style);
            }
        }
        // Where a line to a lower child passes a branch, it goes on down.
        let edge = if s == 0 { x - 2 } else { x + node_w + 1 };
        let ends: Vec<u16> = links
            .iter()
            .filter(|l| l.kind == "spawn")
            .filter_map(|l| {
                names
                    .iter()
                    .take(shown)
                    .position(|n| Some(n) == l.to.as_ref())
            })
            .map(|i| nodes[i].y + node_h / 2)
            .collect();
        for y in ends.iter().filter(|y| ends.iter().any(|o| o > y)) {
            let tee = if s == 0 { "├" } else { "┤" };
            let style = Style::new().fg(p.secondary);
            f.buffer_mut().set_string(edge, *y, tee, style);
        }
    }
    board_card(f, board, view, links, p);
    if hidden > 0 {
        f.render_widget(
            Line::styled(
                format!("+{hidden} more in Mission Control"),
                Style::new().fg(p.muted),
            )
            .centered(),
            Rect {
                y: space.y,
                height: 1,
                ..space
            },
        );
    }
    if links.is_empty() {
        let hint = "No collaboration observed yet · agents given the `swarm mcp` board appear here as they share";
        f.render_widget(
            Line::styled(
                fit(hint, usize::from(inner.width)),
                Style::new().fg(p.secondary),
            )
            .centered(),
            Rect {
                y: inner.bottom() - 2,
                height: 1,
                ..inner
            },
        );
    }
}

/// Too narrow for a picture: still say who is here.
fn names_only(f: &mut Frame, area: Rect, model: &Model, p: Palette) {
    let mut lines = vec![Line::styled("SHARED BOARD", Style::new().fg(p.text))];
    lines.extend(model.agents().iter().map(|a| {
        Line::styled(
            format!(
                "{} {} · {}",
                model.status(a).0,
                model.name(a),
                model.activity(a)
            ),
            Style::new().fg(p.identity(model.slot(&model.name(a)))),
        )
    }));
    f.render_widget(Paragraph::new(lines), area);
}

fn node_card(f: &mut Frame, area: Rect, view: &View, name: &str, links: &[Link], p: Palette) {
    let model = view.model;
    let agents = model.agents();
    let found = agents.iter().position(|a| same(&model.name(a), name));
    let color = p.identity(model.slot(name));
    let mut block = panel("", p).padding(ratatui::widgets::Padding::ZERO);
    if follows(view, name) {
        block = block.border_style(Style::new().fg(p.waiting));
    } else if found == Some(view.ui.picked) {
        block = block.border_style(Style::new().fg(color));
    }
    let inner = block.inner(area);
    f.render_widget(Clear, area);
    f.render_widget(block, area);
    let face_w = if inner.height > 4 { 14 } else { 10 };
    let [face, facts] =
        Layout::horizontal([Constraint::Length(face_w + 1), Constraint::Fill(1)]).areas(inner);
    let a = found.map(|i| agents[i]);
    let past = model.named(name);
    let source = past.map_or(name, |p| &p.provider);
    Look::of(model.slot(name), source, &p)
        .portrait(
            i32::from(face_w),
            i32::from(inner.height) * 2,
            px(p.surface),
        )
        .blit(
            Rect {
                width: face_w,
                ..face
            },
            f.buffer_mut(),
        );
    let shared = links
        .iter()
        .filter(|l| l.to.is_none() && same(&l.from, name))
        .count();
    // Three kinds: here, was here, and known only by what they signed on the board.
    let (symbol, word) = match (a, past) {
        (Some(a), _) => model.status(a),
        (_, Some(_)) => ("◌", "LEFT"),
        _ => ("◇", "BOARD ONLY"),
    };
    let doing = match (a, past) {
        (Some(a), _) => model.activity(a),
        (_, Some(_)) => "Was here earlier",
        _ => "No session seen",
    };
    let w = usize::from(facts.width);
    let bold = Modifier::BOLD;
    let mut lines = vec![
        Line::styled(fit(name, w), Style::new().fg(color).add_modifier(bold)),
        Line::styled(
            format!("{symbol} {word}"),
            Style::new().fg(state_color(word, p)),
        ),
        Line::styled(fit(doing, w), Style::new().fg(p.text)),
        Line::styled(
            fit(&format!("{shared} shared"), w),
            Style::new().fg(p.muted),
        ),
    ];
    if inner.height > 4 {
        lines.insert(0, Line::raw(""));
    }
    f.render_widget(Paragraph::new(lines), facts);
}

fn board_card(f: &mut Frame, area: Rect, view: &View, links: &[Link], p: Palette) {
    let fresh = links
        .iter()
        .rev()
        .find(|l| l.to.is_none())
        .is_some_and(|l| {
            view.now
                .duration_since(l.at)
                .unwrap_or_default()
                .as_secs_f32()
                < PULSE * 1.6
        });
    let edge = if fresh { p.accent } else { p.border };
    let block = panel("", p)
        .border_type(ratatui::widgets::BorderType::Double)
        .border_style(Style::new().fg(edge))
        .style(Style::new().bg(p.surface).fg(p.text));
    let inner = block.inner(area);
    f.render_widget(Clear, area);
    f.render_widget(block, area);
    let [open, active, done] = count(view.model);
    let notices = view.model.board["notices"].as_array().map_or(0, Vec::len);
    let row = |mark: &'static str, n: usize, what: &'static str, color| {
        Line::from(vec![
            Span::styled(format!("  {mark} "), Style::new().fg(color)),
            Span::styled(
                format!("{n:>2} "),
                Style::new().add_modifier(Modifier::BOLD),
            ),
            Span::styled(what, Style::new().fg(p.secondary)),
        ])
    };
    let lines = vec![
        Line::styled(
            "SHARED BOARD",
            Style::new().fg(p.accent).add_modifier(Modifier::BOLD),
        )
        .centered(),
        Line::raw(""),
        row("■", open, "available", p.info),
        row("▣", active, "in progress", p.waiting),
        row("✓", done, "completed", p.working),
        row("▤", notices, "notices", p.text),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

/// One task from its first line on the board to its last, only as recorded.
fn journey(f: &mut Frame, area: Rect, view: &View, task: &Value, p: Palette) {
    let id = task["id"].as_u64().unwrap_or(0);
    let muted = Style::new().fg(p.muted);
    let who = |key: &str| {
        let name = text(&task[key]);
        let ink = p.identity(view.model.slot(&name));
        Line::styled(name, Style::new().fg(ink).add_modifier(Modifier::BOLD))
    };
    let board = || Line::styled("Shared board", Style::new().fg(p.accent));
    let step = |what: &str, key: &str| {
        let at = stamp(crate::board::time(&task[key]), view.model);
        vec![
            Line::styled("  │", muted),
            Line::from(vec![
                Span::styled("  │ ", muted),
                Span::raw(format!("{what} ")),
                Span::styled(at, muted),
            ]),
            Line::styled("  ▼", muted),
        ]
    };
    let mut lines = vec![
        Line::styled(text(&task["title"]), Style::new().fg(p.text)),
        Line::raw(""),
        who("added_by"),
    ];
    lines.extend(step("Added", "at"));
    lines.push(board());
    if task["owner"].is_string() {
        lines.extend(step("Claimed", "claimed_at"));
        lines.push(who("owner"));
        if task["done"] == true {
            lines.extend(step("Completed", "done_at"));
            lines.push(board());
        } else {
            lines.push(Line::styled("  in progress", muted));
        }
    } else {
        lines.push(Line::styled("  not claimed yet", muted));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled("n: next task", muted));
    let title = format!(" TASK #{id:02} ");
    f.render_widget(
        Paragraph::new(lines)
            .wrap(ratatui::widgets::Wrap { trim: false })
            .block(panel(title, p)),
        area,
    );
}

fn feed(f: &mut Frame, area: Rect, view: &View, links: &[Link], p: Palette) {
    if let Some(task) = followed(view) {
        return journey(f, area, view, task, p);
    }
    let block = panel(" COLLABORATION ", p);
    if links.is_empty() {
        let help = "Nothing shared yet.\n\nGive agents the shared board:\n\nclaude --mcp-config '{\"mcpServers\":\n {\"swarm\":{\"command\":\"swarm\",\n  \"args\":[\"mcp\"]}}}'";
        let help = if area.height < 10 {
            "Nothing shared yet. Agents need the `swarm mcp` board: see the README."
        } else {
            help
        };
        let help = Paragraph::new(help)
            .style(Style::new().fg(p.muted))
            .block(block);
        return f.render_widget(help, area);
    }
    let note = |l: &Link| -> Option<String> {
        // The words behind an action: a notice's text or a task's title.
        let by = |v: &Value, key: &str, at: &str| {
            same(&text(&v[key]), &l.from) && crate::board::time(&v[at]) == l.at
        };
        let board = &view.model.board;
        match l.kind.as_str() {
            "board.publish_notice" => board["notices"]
                .as_array()?
                .iter()
                .find(|n| by(n, "by", "at"))
                .map(|n| text(&n["text"])),
            "board.add_task" => tasks(view.model)
                .iter()
                .find(|t| by(t, "added_by", "at"))
                .map(|t| text(&t["title"])),
            _ => None,
        }
    };
    let inner = block.inner(area);
    let width = usize::from(inner.width);
    let mut lines: Vec<Line> = Vec::new();
    for l in links {
        let mark = match l.kind.as_str() {
            "handover" => "⇄",
            "spawn" => "▸",
            "board.complete_task" => "✓",
            _ => "◆",
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:>7}  ", stamp(l.at, view.model)),
                Style::new().fg(p.muted),
            ),
            Span::styled(
                format!("{:<9} ", fit(&l.from, 9)),
                Style::new().fg(p.identity(view.model.slot(&l.from))),
            ),
            Span::styled(format!("{mark} "), Style::new().fg(p.info)),
            Span::styled(
                fit(&l.label, width.saturating_sub(21)),
                Style::new().fg(p.text),
            ),
        ]));
        if let Some(note) = note(l).filter(|_| area.height > 16) {
            lines.push(Line::styled(
                format!("{:21}{}", "", fit(&note, width.saturating_sub(21))),
                Style::new().fg(p.muted),
            ));
        }
    }
    let skip = lines.len().saturating_sub(usize::from(inner.height));
    f.render_widget(Paragraph::new(lines.split_off(skip)).block(block), area);
}
