//! The SwarmHQ office: our own floor plan, sized to the agents present, where each
//! character stands for observed state only. Working or waiting: at their desk. Idle
//! for a while: the lounge, except swarm's own workers, who keep their desks. Just used the shared board: standing at the noticeboard.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pixtuoid_core::AgentId;
use pixtuoid_core::state::{ActivityState, AgentSlot, ToolKind};
use pixtuoid_scene::theme::{ALL_THEMES, theme_by_name};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

use crate::art::{self, Canvas, Look, Pose, Px, WOOD, WOOD_DARK, WOOD_LIT, hex, mix, noise, px};
use crate::model::Model;
use crate::theme::Palette;

/// Pixtuoid's own default is `normal`; ours is not. `t` cycles the rest.
const DEFAULT_THEME: &str = "tokyo-night";
/// Gaps between tool calls are shorter than this: stay seated through them.
const SETTLE: Duration = Duration::from_secs(6);
/// How long a board action keeps its author at the noticeboard.
const AT_BOARD: Duration = Duration::from_secs(5);
/// How long the two sides of a task hand-off then spend at the table.
const AT_TABLE: Duration = Duration::from_secs(6);
/// How long a finished task is celebrated.
const CHEER: Duration = Duration::from_secs(5);
/// Someone in the way this long is squeezed past, so nobody is ever stuck.
const PATIENCE: f32 = 1.5;
/// Pixels a second.
const PACE: f32 = 30.0;
/// Wider rooms would only add empty floor; the office is centred instead.
const MAX_WIDTH: u16 = 176;
/// From the top of a monitor to the feet of whoever sits there.
const DESK_FEET: i32 = 21;

type Spot = (i32, i32);

/// Where everything stands, in pixels.
struct Plan {
    w: i32,
    h: i32,
    /// Height of the back wall.
    wall: i32,
    /// Top centre of each workstation.
    desks: Vec<Spot>,
    desk_w: i32,
    /// Empty places in the desk grid, filled with greenery instead of unused desks.
    spare: Vec<Spot>,
    board: (i32, i32, i32, i32),
    /// Top left of the lounge, and its size.
    lounge: (i32, i32, i32, i32),
    sofa: (i32, i32, i32),
    meeting: Option<Spot>,
    /// Places to be idle, all seats.
    idle: Vec<Spot>,
    /// Places to stand at the noticeboard.
    queue: usize,
}

impl Plan {
    fn new(w: i32, h: i32, agents: usize) -> Option<Self> {
        if w < 60 || h < 40 {
            return None;
        }
        let want = agents.max(2) as i32;
        let hall = w >= 80 && h >= 60;
        let low = if hall { 0 } else { 14 }; // a narrow room has its sofa below the desks
        let wall = if hall { (h * 2 / 9).clamp(12, 20) } else { 8 };
        let top = wall - if hall { 3 } else { 4 };
        let side = if hall { 32 } else { 0 };
        let rows = ((h - top - low) / 26).max(1);
        let mut cols = if hall || rows > 1 { 2 } else { 4 };
        while cols * rows < want && (cols + 1) * 18 + side <= w {
            cols += 1;
        }
        let pitch = ((w - side) / cols).min(if hall { 34 } else { 44 });
        let row_pitch = ((h - top - low) / rows).min(33);
        let mut places = (0..rows)
            .flat_map(|r| (0..cols).map(move |c| (c * pitch + pitch / 2 + 1, top + r * row_pitch)));
        let desks: Vec<Spot> = places.by_ref().take(want as usize).collect();
        let spare = places.collect();
        let (lounge, meeting) = if hall {
            let left = cols * pitch + 2;
            let rest = w - left;
            let apart = rest >= 82;
            let lw = if apart { 40 } else { rest - 2 };
            let floor = h - wall;
            let meeting = if apart {
                Some((left + (rest - lw) / 2 - 1, wall + floor / 2 + 1))
            } else {
                (floor >= 58 && rest >= 42).then_some((left + rest / 2, wall + 22))
            };
            let lh = 27;
            ((w - lw - 2, h - lh - 1, lw, lh), meeting)
        } else {
            ((w - 52, h - 12, 50, 11), None)
        };
        let (lx, ly, lw, _) = lounge;
        let sofa_w = if hall { (lw - 10).min(32) } else { 30 };
        let sofa = if hall {
            (lx + (lw - sofa_w) / 2, ly + 4, sofa_w)
        } else {
            (lx + 10, h - 14, sofa_w)
        };
        let seat = sofa.1 + 12;
        let mut idle = vec![
            (sofa.0 + sofa_w / 4 + 1, seat),
            (sofa.0 + sofa_w * 3 / 4, seat),
        ];
        // Cushions either side of the coffee table.
        if hall {
            idle.extend([(lx + 6, h - 3), (lx + lw - 6, h - 3)]);
        }
        let bw = if hall { 30.min(w - lx - 2) } else { 22 };
        Some(Self {
            w,
            h,
            wall,
            desks,
            desk_w: if pitch >= 26 { 24 } else { 16 },
            spare,
            board: (w - bw - 2, 1, bw, wall - 3),
            lounge,
            sofa,
            meeting,
            idle,
            queue: if bw >= 30 { 3 } else { 2 },
        })
    }

    /// All of a desk and its chair: x, y, width, height.
    fn workstation(&self, i: usize) -> (i32, i32, i32, i32) {
        let ((x, y), w) = (self.desks[i], self.desk_w + 2);
        (x - w / 2, y - 1, w, DESK_FEET + 4)
    }

    fn feet(&self, goal: Goal) -> Spot {
        match goal {
            Goal::Desk(i) => (self.desks[i].0, self.desks[i].1 + DESK_FEET),
            Goal::Idle(i) => self.idle[i],
            Goal::Board(i) => (self.board.0 + 5 + i as i32 * 10, self.wall + 14),
            Goal::Table(i) => self.meeting.map_or((0, 0), |(x, y)| {
                (if i == 0 { x - 15 } else { x + 15 }, y + 8)
            }),
            Goal::Out => (-8, self.h - 5),
        }
    }

    /// Middle of the shelves and servers along the wall: only where the meeting area
    /// has a column of its own.
    fn cabinets(&self) -> Option<i32> {
        let (x, _) = self.meeting?;
        (x + 20 < self.lounge.0).then_some(x)
    }

    /// Whether feet may cross `(x, y)`.
    fn open(&self, x: i32, y: i32) -> bool {
        let hits = |bx: i32, by: i32, bw: i32, bh: i32| {
            x > bx - 4 && x < bx + bw + 4 && y >= by && y < by + bh
        };
        let hall = self.lounge.3 > 20;
        y > self.wall + 5
            && x < self.w - 5
            && !(hall && hits(self.w - 9, self.wall + 8, 9, 6))
            && !self
                .cabinets()
                .is_some_and(|x| hits(x - 21, self.wall, 39, 16))
            && !self.spare.iter().any(|&(x, y)| hits(x - 21, y + 14, 33, 8))
            && !self
                .desks
                .iter()
                .any(|&(cx, y)| hits(cx - self.desk_w / 2, y + 6, self.desk_w, 19))
            && !hits(self.sofa.0, self.sofa.1, self.sofa.2, 14)
            && !self
                .meeting
                .is_some_and(|(mx, my)| hits(mx - 9, my - 4, 18, 12))
    }

    /// The way from `from` to `to`: cheapest route on a 2-pixel grid, through
    /// furniture only where a seat leaves no other way, and around `people` standing
    /// about. Returned last step first.
    fn route(&self, from: Spot, to: Spot, people: &[Spot]) -> Vec<Spot> {
        const CELL: i32 = 2;
        let (cols, rows) = (self.w / CELL + 10, self.h / CELL + 1);
        // Shifted right so the way out, left of the room, is on the grid too.
        let cell = |(x, y): Spot| {
            (
                (x / CELL + 5).clamp(0, cols - 1),
                (y / CELL).clamp(0, rows - 1),
            )
        };
        let point = |(c, r): Spot| ((c - 5) * CELL, r * CELL);
        let index = |(c, r): Spot| (r * cols + c) as usize;
        let around = |(c, r): Spot| {
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .map(|(dc, dr)| (c + dc, r + dr))
                .into_iter()
                .filter(|&(c, r)| c >= 0 && r >= 0 && c < cols && r < rows)
        };
        let mut cost = vec![u32::MAX; (cols * rows) as usize];
        // Outside the left edge is only for coming and going, not a shortcut.
        let leaving = from.0 < 0 || to.0 < 0;
        let (start, goal) = (cell(from), cell(to));
        let mut heap = BinaryHeap::from([(Reverse(0), goal)]);
        cost[index(goal)] = 0;
        while let Some((Reverse(d), at)) = heap.pop() {
            if at == start {
                break;
            }
            if d > cost[index(at)] {
                continue;
            }
            for next in around(at) {
                let (x, y) = point(next);
                let crowded = people.iter().any(|&p| near((x, y), p));
                let d = d + match self.open(x, y) && (x > 4 || leaving) {
                    true if crowded => 12,
                    true => 1,
                    false => 40,
                };
                if d < cost[index(next)] {
                    cost[index(next)] = d;
                    heap.push((Reverse(d), next));
                }
            }
        }
        // Downhill from the start, turning only when straight on is no longer best.
        let (mut at, mut heading) = (start, (0, 0));
        let mut path = Vec::new();
        while at != goal && path.len() < cost.len() {
            let ahead = (at.0 + heading.0, at.1 + heading.1);
            let Some(next) = around(at).min_by_key(|&n| (cost[index(n)], n != ahead)) else {
                break;
            };
            heading = (next.0 - at.0, next.1 - at.1);
            at = next;
            path.push(point(at));
        }
        path.pop();
        path.push(to);
        path.reverse();
        path
    }
}

/// Whether two people with feet here would overlap.
fn near(a: Spot, b: Spot) -> bool {
    (a.0 - b.0).abs() < 8 && (a.1 - b.1).abs() < 4
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goal {
    Desk(usize),
    Idle(usize),
    Board(usize),
    /// After a hand-off: who added the task, who claimed it.
    Table(usize),
    /// Off the left edge: how people come and go.
    Out,
}

struct Walker {
    x: f32,
    y: f32,
    desk: Option<usize>,
    goal: Goal,
    path: Vec<Spot>,
    facing: Pose,
    walked: f32,
    /// Seconds spent waiting for someone to get out of the way; negative while
    /// squeezing past.
    blocked: f32,
}

impl Walker {
    fn feet(&self) -> Spot {
        (self.x as i32, self.y as i32)
    }
}

/// A character as drawn in the current frame: the one source for label positions.
#[derive(Clone, Copy)]
struct Drawn {
    id: AgentId,
    x: i32,
    top: i32,
    feet: i32,
}

/// Something in the office that can be clicked.
#[derive(Debug, PartialEq)]
pub enum Hit {
    Person(AgentId),
    /// One of the desks swarm runs a session at.
    Desk(usize),
}

/// A name and activity, placed in terminal cells.
pub struct Label {
    pub id: AgentId,
    pub area: Rect,
    name: String,
    doing: Option<String>,
}

pub struct Office {
    theme: usize,
    /// What each agent last did on the board, while it is news.
    news: HashMap<AgentId, String>,
    /// `m`: no decorative loops, and people are simply where they should be.
    pub still: bool,
    /// The sessions swarm runs itself, one for each of the first desks. Empty when it
    /// cannot run any (demo, replay).
    pub workers: Vec<Option<String>>,
    /// What runs at those desks.
    pub names: Vec<String>,
    /// Which of those desks is chosen.
    pub desk: usize,
    plan: Option<Plan>,
    built_for: (u16, u16, usize),
    people: HashMap<AgentId, Walker>,
    last: Option<SystemTime>,
    frame: Option<Canvas>,
    drawn: Vec<Drawn>,
    /// Agents that just completed a task.
    cheering: HashSet<AgentId>,
    /// Agents this room has no desk for.
    unseated: usize,
}

/// The office's part of a cell area: all of it, or the middle of a very wide one.
fn room(area: Rect) -> Rect {
    let width = area.width.min(MAX_WIDTH);
    Rect {
        x: area.x + (area.width - width) / 2,
        width,
        ..area
    }
}

impl Office {
    pub fn new() -> Self {
        let default = theme_by_name(DEFAULT_THEME).map(|t| t.name);
        Self {
            theme: ALL_THEMES
                .iter()
                .position(|t| Some(t.name) == default)
                .unwrap_or(0),
            news: HashMap::new(),
            still: false,
            workers: Vec::new(),
            names: Vec::new(),
            desk: 0,
            plan: None,
            built_for: (0, 0, 0),
            people: HashMap::new(),
            last: None,
            frame: None,
            drawn: Vec::new(),
            cheering: HashSet::new(),
            unseated: 0,
        }
    }

    pub fn next_theme(&mut self) {
        self.theme = (self.theme + 1) % ALL_THEMES.len();
    }

    pub fn palette(&self) -> Palette {
        Palette::of(ALL_THEMES[self.theme])
    }

    /// Keeps the theme, forgets where everyone was (after a seek).
    pub fn reset(&mut self) {
        *self = Self {
            theme: self.theme,
            still: self.still,
            workers: std::mem::take(&mut self.workers),
            desk: self.desk,
            ..Self::new()
        };
    }

    /// Moves everyone to `now` and paints the room for a cell area of `area`.
    pub fn render(&mut self, model: &Model, area: Rect, now: SystemTime, picked: usize) {
        let area = room(area);
        let agents = model.agents();
        // Desks come in pairs, so the room does not change shape with every arrival.
        let kept = self.workers.len();
        let own = agents.iter().filter(|a| self.own_desk(a).is_some()).count();
        let places = (kept + agents.len() - own).next_multiple_of(2);
        let size = (area.width, area.height, places);
        if self.built_for != size {
            self.built_for = size;
            self.plan = Plan::new(i32::from(area.width), i32::from(area.height) * 2, places);
            self.people.clear();
        }
        self.drawn.clear();
        let Some(plan) = self.plan.take() else {
            self.frame = None;
            return;
        };
        self.walk(&plan, model, &agents, now);
        let selected = agents.get(picked).map(|a| a.agent_id);
        self.frame = Some(self.paint_room(&plan, model, &agents, now, selected));
        self.plan = Some(plan);
    }

    /// The desk kept for a session swarm runs. Its subagents sit with everyone else.
    fn own_desk(&self, a: &AgentSlot) -> Option<usize> {
        let mine = |s: &Option<String>| s.as_deref() == Some(&*a.session_id);
        self.workers
            .iter()
            .position(mine)
            .filter(|_| a.parent_id.is_none())
    }

    fn walk(&mut self, plan: &Plan, model: &Model, agents: &[&AgentSlot], now: SystemTime) {
        let step = self
            .last
            .and_then(|last| now.duration_since(last).ok())
            .filter(|d| *d < Duration::from_secs(2));
        self.last = Some(now);
        self.people
            .retain(|id, _| agents.iter().any(|a| a.agent_id == *id));
        let since = |t: SystemTime| now.duration_since(t).unwrap_or(Duration::MAX);
        // Each agent's newest board action, if recent.
        self.news.clear();
        let mut finished = HashSet::new();
        for e in crate::board::events(&model.board) {
            if since(e.at) >= AT_BOARD.max(CHEER) {
                continue;
            }
            if let Some(p) = model.named(&e.who) {
                if e.kind == "board.complete_task" && since(e.at) < CHEER {
                    finished.insert(p.id);
                }
                if since(e.at) < AT_BOARD {
                    self.news.insert(p.id, e.what);
                }
            }
        }
        self.cheering = finished;
        let table = plan.meeting.and_then(|_| hand_off(model, now));
        self.unseated = 0;
        for a in agents {
            let taken: Vec<(AgentId, Option<usize>, Goal)> = self
                .people
                .iter()
                .filter(|(id, _)| **id != a.agent_id)
                .map(|(id, w)| (*id, w.desk, w.goal))
                .collect();
            let free = |n: usize, goal: fn(usize) -> Goal| {
                (0..n).map(goal).find(|g| taken.iter().all(|t| t.2 != *g))
            };
            let mine = self.people.get(&a.agent_id);
            let own = self.own_desk(a);
            let kept = self.workers.len();
            let desk = own
                .or_else(|| mine.and_then(|w| w.desk).filter(|i| *i >= kept))
                .or_else(|| {
                    (kept..plan.desks.len()).find(|i| taken.iter().all(|t| t.1 != Some(*i)))
                });
            let Some(seat) = desk else {
                self.unseated += 1;
                continue;
            };
            let word = model.status(a).1;
            // Only someone not seen working is free to sit down over a hand-off.
            let meets = table
                .and_then(|pair| pair.iter().position(|id| *id == a.agent_id))
                .filter(|_| matches!(word, "IDLE" | "ACTIVE"));
            let current = mine.map(|w| w.goal);
            let goal = if a.exiting_at.is_some() {
                Goal::Out
            } else if self.news.contains_key(&a.agent_id) {
                current
                    .filter(|g| matches!(g, Goal::Board(_)))
                    .or_else(|| free(plan.queue, Goal::Board))
                    .unwrap_or(Goal::Desk(seat))
            } else if let Some(side) = meets {
                Goal::Table(side)
            // SwarmHQ's own workers stay put: their desk is where you reach them.
            } else if own.is_none() && word == "IDLE" && since(a.state_started_at) > SETTLE {
                current
                    .filter(|g| matches!(g, Goal::Idle(_)))
                    .or_else(|| free(plan.idle.len(), Goal::Idle))
                    .unwrap_or(Goal::Desk(seat))
            } else {
                Goal::Desk(seat)
            };
            let still = self.still || step.is_none();
            // Someone who joins while we watch walks in; the rest are already here.
            let joining = !still
                && since(a.created_at) < Duration::from_secs(2)
                && a.created_at > model.started + Duration::from_millis(500);
            let others: Vec<(Spot, bool)> = self
                .people
                .iter()
                .filter(|(id, _)| **id != a.agent_id)
                .map(|(id, w)| {
                    // Of two people on the move, the one with the lower id goes first.
                    let yields = w.path.is_empty() || a.agent_id < *id;
                    (w.feet(), yields)
                })
                .collect();
            let standing = || -> Vec<Spot> { others.iter().filter(|o| o.1).map(|o| o.0).collect() };
            let w = self.people.entry(a.agent_id).or_insert_with(|| {
                let from = if joining { Goal::Out } else { goal };
                let (x, y) = plan.feet(from);
                Walker {
                    x: x as f32,
                    y: y as f32,
                    desk: Some(seat),
                    goal: from,
                    path: Vec::new(),
                    facing: Pose::Front,
                    walked: 0.0,
                    blocked: 0.0,
                }
            });
            w.desk = Some(seat);
            if w.goal != goal {
                w.goal = goal;
                w.path = plan.route(w.feet(), plan.feet(goal), &standing());
                w.blocked = 0.0;
            }
            if still {
                let (x, y) = plan.feet(goal);
                (w.x, w.y) = (x as f32, y as f32);
                w.path.clear();
                continue;
            }
            let secs = step.unwrap_or_default().as_secs_f32();
            if let Some(&next) = w.path.last() {
                let here = w.feet();
                let ahead = (
                    here.0 + (next.0 - here.0).signum() * 3,
                    here.1 + (next.1 - here.1).signum() * 3,
                );
                // Walking into someone; walking away from them is always fine.
                let gap = |p: Spot, q: Spot| (p.0 - q.0).abs() + (p.1 - q.1).abs();
                let bump = others
                    .iter()
                    .find(|(o, _)| o.0 > 0 && near(ahead, *o) && gap(ahead, *o) < gap(here, *o));
                match bump {
                    _ if w.blocked < 0.0 => w.blocked = (w.blocked + secs).min(0.0),
                    // Forgotten slowly, so dodging back and forth runs out of patience too.
                    None => w.blocked = (w.blocked - secs / 4.0).max(0.0),
                    Some(_) if w.blocked >= PATIENCE => w.blocked = -PATIENCE,
                    Some((_, yields)) => {
                        // They will not move out of the way: look for a way around, once.
                        if *yields && w.blocked == 0.0 {
                            w.path = plan.route(here, plan.feet(goal), &standing());
                        }
                        w.blocked += secs;
                        continue;
                    }
                }
            }
            let mut left = PACE * secs;
            while let Some(&(tx, ty)) = w.path.last() {
                let (dx, dy) = (tx as f32 - w.x, ty as f32 - w.y);
                let far = dx.hypot(dy);
                if far > 0.5 {
                    w.facing = match (dx.abs() > dy.abs(), dx > 0.0, dy > 0.0) {
                        (true, true, _) => Pose::Right,
                        (true, false, _) => Pose::Left,
                        (_, _, true) => Pose::Front,
                        _ => Pose::Back,
                    };
                }
                if far > left {
                    w.x += dx / far * left;
                    w.y += dy / far * left;
                    w.walked += left;
                    break;
                }
                (w.x, w.y) = (tx as f32, ty as f32);
                w.walked += far;
                left -= far;
                w.path.pop();
            }
        }
    }

    fn paint_room(
        &mut self,
        plan: &Plan,
        model: &Model,
        agents: &[&AgentSlot],
        now: SystemTime,
        selected: Option<AgentId>,
    ) -> Canvas {
        let p = self.palette();
        let t = if self.still {
            0
        } else {
            now.duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64
                % 86_400_000 // small enough for pixel arithmetic
        };
        let mut c = Canvas::new(plan.w, plan.h, px(p.background));
        floor(&mut c, plan, &p);
        back_wall(&mut c, plan, &p, t);
        noticeboard(&mut c, plan.board, model, &p);
        lounge(&mut c, plan, &p, t);

        // Who sits where, and what their screen shows.
        let at_desk = |i: usize| {
            agents.iter().find(|a| {
                self.people
                    .get(&a.agent_id)
                    .is_some_and(|w| w.goal == Goal::Desk(i) && w.path.is_empty())
            })
        };
        let screens: Vec<Option<&AgentSlot>> =
            (0..plan.desks.len()).map(|i| at_desk(i).copied()).collect();
        for (i, &(x, y)) in plan.desks.iter().enumerate() {
            let (color, strength) = match screens[i].map(|a| model.status(a).1) {
                Some("WORKING") => (screen_light(i), 0.30),
                Some("ACTIVE") => (screen_light(i), 0.20),
                Some("WAITING") => (px(p.waiting), 0.26),
                _ => (screen_light(i), 0.08),
            };
            c.glow((x, y + 13), (plan.desk_w * 3 / 4 + 2, 14), color, strength);
        }

        if self.desk < self.workers.len() {
            let (x, y, w, h) = plan.workstation(self.desk);
            let ink = px(p.accent);
            c.rect(x, y, w, 1, ink);
            c.rect(x, y + h - 1, w, 1, ink);
            c.rect(x, y, 1, h, ink);
            c.rect(x + w - 1, y, 1, h, ink);
        }

        // Back to front by where each thing touches the floor.
        let mut order: Vec<(i32, Piece)> = Vec::new();
        for (i, &(_, y)) in plan.desks.iter().enumerate() {
            order.push((y + 15, Piece::Desk(i)));
            order.push((y + DESK_FEET + 1, Piece::Chair(i)));
        }
        for (i, &(x, y)) in plan.spare.iter().enumerate() {
            order.push((y + 20, Piece::Green(x, y + 20, i)));
        }
        order.push((plan.sofa.1 + 11, Piece::Sofa));
        if let Some((x, y)) = plan.meeting {
            order.push((y + 8, Piece::Table(x, y)));
            order.push((y + 7, Piece::Stool(x - 15, y + 9)));
            order.push((y + 7, Piece::Stool(x + 15, y + 9)));
        }
        for (n, a) in agents.iter().enumerate() {
            if let Some(w) = self.people.get(&a.agent_id) {
                order.push((w.y as i32, Piece::Person(n)));
                if let (Goal::Idle(i @ 2..), true) = (w.goal, w.path.is_empty()) {
                    let (x, y) = plan.idle[i];
                    order.push((y - 1, Piece::Stool(x, y + 1)));
                }
            }
        }
        order.sort_by_key(|o| o.0);
        for (_, piece) in order {
            match piece {
                Piece::Desk(i) => desk(
                    &mut c,
                    plan,
                    i,
                    screens[i].map(|a| (a, model.shown(a))),
                    &p,
                    t,
                ),
                Piece::Chair(i) => chair(&mut c, plan.desks[i], screens[i].is_some()),
                Piece::Green(x, y, i) => {
                    art::shelf(&mut c, x - 7, y);
                    art::plant(&mut c, x + 7, y);
                    if i % 2 == 1 {
                        art::plant(&mut c, x - 17, y);
                    }
                }
                Piece::Sofa => {
                    let (x, y, w) = plan.sofa;
                    art::sofa(&mut c, x, y, w, mix(px(p.accent), px(p.background), 0.52));
                }
                Piece::Table(x, y) => art::table(&mut c, x, y, 9, 4),
                Piece::Stool(x, y) => art::stool(&mut c, x, y),
                Piece::Person(n) => {
                    let a = agents[n];
                    let w = &self.people[&a.agent_id];
                    let drawn = person(&mut c, w, a, model, &p, t, selected);
                    if self.cheering.contains(&a.agent_id) {
                        confetti(&mut c, drawn.x, drawn.top, &p, t);
                    }
                    self.drawn.push(drawn);
                }
            }
        }
        // Lamp light falls over people and furniture alike.
        let (lx, ly, _, lh) = plan.lounge;
        if lh > 20 {
            c.glow((lx + 6, ly + 10), (22, 15), [255, 184, 108], 0.16);
            c.glow((lx + 6, ly + 3), (6, 6), [255, 214, 150], 0.18);
        }
        c
    }

    /// Whether the last render had room for an office.
    pub fn drawn(&self) -> bool {
        self.frame.is_some()
    }

    pub fn paint(&self, area: Rect, buf: &mut Buffer) {
        if let Some(frame) = &self.frame {
            frame.blit(room(area), buf);
        }
    }

    /// Where each name goes: centred under its character, else beside or above it,
    /// never on another name. Reads the positions the frame was painted from.
    pub fn labels(&self, area: Rect, model: &Model, picked: usize) -> Vec<Label> {
        let area = room(area);
        let selected = model.agents().get(picked).map(|a| a.agent_id);
        let mut people = self.drawn.clone();
        // The picked agent gets the best place, then whoever stands nearest the front.
        people.sort_by_key(|d| (selected != Some(d.id), Reverse(d.feet), d.x));
        let bodies: Vec<(AgentId, Rect)> = people
            .iter()
            .map(|d| {
                let (x, y) = (i32::from(area.x) + d.x - 4, i32::from(area.y) + d.top / 2);
                let rows = (d.feet - d.top + 1) / 2;
                let rect = Rect::new(x.max(0) as u16, y.max(0) as u16, 8, rows.max(1) as u16);
                (d.id, rect)
            })
            .collect();
        let mut placed: Vec<Label> = Vec::new();
        for d in &people {
            let Some(a) = model.scene.agents.get(&d.id) else {
                continue;
            };
            if d.x < 0 || d.x >= i32::from(area.width) {
                continue;
            }
            let name = format!(" {} {} ", model.status(a).0, model.name(a));
            let news = self
                .news
                .get(&d.id)
                .filter(|_| model.status(a).1 != "WAITING");
            let doing = format!(" {} ", news.map_or(model.shown(a), String::as_str));
            let wide = |s: &str| s.chars().count() as i32;
            let below = (d.feet + 2) / 2;
            let above = d.top / 2;
            // (rows, x, y) of every place worth trying, best first.
            let mut tries = Vec::new();
            for rows in [2, 1] {
                let w = if rows == 2 {
                    wide(&name).max(wide(&doing))
                } else {
                    wide(&name)
                };
                let mid = d.x - w / 2;
                tries.extend([
                    (rows, w, mid, below),
                    (rows, w, mid, above - rows),
                    (rows, w, d.x + 7, (d.top + d.feet) / 4),
                    (rows, w, d.x - 7 - w, (d.top + d.feet) / 4),
                    (rows, w, mid, below + 1),
                    (rows, w, mid, below + 2),
                ]);
            }
            let place = |&(rows, w, x, y): &(i32, i32, i32, i32), over_people: bool| {
                // Slide in from an edge a little, but stay by the character.
                let slid = x.clamp(0, (i32::from(area.width) - w).max(0));
                let fits = y >= 0
                    && y + rows <= i32::from(area.height)
                    && w <= i32::from(area.width)
                    && (slid - x).abs() <= w / 2;
                let rect = Rect::new(
                    area.x + slid as u16,
                    area.y + y.max(0) as u16,
                    w as u16,
                    rows as u16,
                );
                let clear = placed.iter().all(|l| !l.area.intersects(rect))
                    && (over_people
                        || bodies
                            .iter()
                            .all(|(id, b)| *id == d.id || !b.intersects(rect)));
                (fits && clear).then_some((rect, rows))
            };
            // In a crowd a name may cover someone's legs, but never another name.
            let spot = tries
                .iter()
                .find_map(|t| place(t, false))
                .or_else(|| tries.iter().find_map(|t| place(t, true)));
            // Nowhere free: the inspector and feed still name them.
            if let Some((rect, rows)) = spot {
                placed.push(Label {
                    id: d.id,
                    area: rect,
                    name,
                    doing: (rows == 2).then_some(doing),
                });
            }
        }
        placed
    }

    /// What was clicked, by the last picture drawn.
    pub fn hit(&self, area: Rect, model: &Model, picked: usize, at: Position) -> Option<Hit> {
        let labels = self.labels(area, model, picked);
        if let Some(l) = labels.iter().find(|l| l.area.contains(at)) {
            return Some(Hit::Person(l.id));
        }
        let room = room(area);
        if !room.contains(at) {
            return None;
        }
        let (x, y) = (i32::from(at.x - room.x), i32::from(at.y - room.y) * 2);
        let on = |d: &&Drawn| (x - d.x).abs() <= 5 && y + 1 >= d.top && y <= d.feet;
        if let Some(d) = self.drawn.iter().rev().find(on) {
            return Some(Hit::Person(d.id));
        }
        let plan = self.plan.as_ref()?;
        (0..self.workers.len().min(plan.desks.len()))
            .find(|i| {
                let (dx, dy, w, h) = plan.workstation(*i);
                // The sign under a free desk belongs to it.
                (dx..dx + w).contains(&x) && (dy - 1..dy + h + 3).contains(&y)
            })
            .map(Hit::Desk)
    }

    /// Numbers on the desks swarm runs, and an invitation at the free ones.
    fn paint_desks(
        &self,
        area: Rect,
        buf: &mut Buffer,
        p: Palette,
        model: &Model,
        labels: &[Label],
    ) {
        let Some(plan) = self.plan.as_ref() else {
            return;
        };
        for (i, session) in self.workers.iter().enumerate().take(plan.desks.len()) {
            let (x, y, w, _) = plan.workstation(i);
            let mut sign = |text: &str, x: i32, y: i32, style: Style| {
                let width = text.chars().count() as u16;
                let rect = Rect::new(area.x + x.max(0) as u16, area.y + y as u16, width, 1);
                if area.contains(rect.as_position())
                    && rect.right() <= area.right()
                    && labels.iter().all(|l| !l.area.intersects(rect))
                {
                    buf.set_string(rect.x, rect.y, text, style.bg(p.deep));
                }
            };
            let ink = if i == self.desk {
                p.accent
            } else {
                p.secondary
            };
            sign(
                &format!(" {} ", i + 1),
                x,
                (y + 1) / 2,
                Style::new().fg(ink),
            );
            let mut below = |text: &str, row: i32, color: Color| {
                let text = crate::ui::fit(text, w.max(0) as usize);
                let middle = x + (w - text.chars().count() as i32) / 2;
                let at = (y + DESK_FEET + 5) / 2 + row;
                sign(&text, middle, at, Style::new().fg(color));
            };
            match session {
                None if w > 20 => below(" + Start agent ", 0, ink),
                None => below(" + Start ", 0, ink),
                Some(s) if !crate::term::observed(model, s) => {
                    let name = self.names.get(i).map_or("", String::as_str);
                    below(&format!(" {name} "), 0, ink);
                    below(" no activity data ", 1, p.muted);
                }
                Some(_) => {}
            }
        }
    }

    pub fn paint_labels(&self, area: Rect, buf: &mut Buffer, model: &Model, picked: usize) {
        let p = self.palette();
        let labels = self.labels(area, model, picked);
        self.paint_zones(room(area), buf, p, &labels);
        self.paint_desks(room(area), buf, p, model, &labels);
        let selected = model.agents().get(picked).map(|a| a.agent_id);
        for label in labels {
            let Some(a) = model.scene.agents.get(&label.id) else {
                continue;
            };
            let color = p.identity(model.slot(&model.name(a)));
            let mut style = Style::new()
                .fg(color)
                .bg(p.deep)
                .add_modifier(Modifier::BOLD);
            if selected == Some(label.id) {
                style = style.fg(p.deep).bg(color);
            }
            let w = usize::from(label.area.width);
            let centre = |s: &str| format!("{s:^w$}");
            buf.set_string(label.area.x, label.area.y, centre(&label.name), style);
            if let Some(doing) = &label.doing {
                let style = Style::new()
                    .fg(if model.status(a).1 == "WAITING" {
                        p.waiting
                    } else {
                        p.secondary
                    })
                    .bg(p.deep);
                buf.set_string(label.area.x, label.area.y + 1, centre(doing), style);
            }
        }
        if self.unseated > 0 && self.frame.is_some() {
            let more = format!(" +{} more · see Mission Control ", self.unseated);
            let style = Style::new().fg(p.text).bg(p.deep);
            buf.set_string(area.x + 1, area.bottom().saturating_sub(1), more, style);
        }
    }

    /// Zone names, set into the floor: each cell keeps the colour under it.
    fn paint_zones(&self, area: Rect, buf: &mut Buffer, p: Palette, labels: &[Label]) {
        let Some(plan) = self.plan.as_ref().filter(|p| p.lounge.3 > 20) else {
            return;
        };
        let (lx, ly, lw, lh) = plan.lounge;
        let mut zones = vec![
            ("ENGINEERING", 2, plan.h - 1),
            ("LOUNGE", lx + lw / 2 - 3, ly + lh - 1),
        ];
        if let Some((x, y)) = plan.meeting {
            zones.push(("COLLABORATION", x - 6, y - 8));
        }
        for (name, x, y) in zones {
            // Half a word behind someone's name reads as a mistake: leave it out.
            let sign = Rect::new(
                area.x + x as u16,
                area.y + (y / 2) as u16,
                name.len() as u16,
                1,
            );
            if labels.iter().any(|l| l.area.intersects(sign)) {
                continue;
            }
            for (i, letter) in name.chars().enumerate() {
                let at = (area.x + (x + i as i32) as u16, area.y + (y / 2) as u16);
                if let Some(cell) = buf.cell_mut(at) {
                    let ground = cell.bg;
                    let ink = mix(px(ground), px(p.text), 0.5);
                    cell.set_char(letter)
                        .set_fg(ratatui::style::Color::Rgb(ink[0], ink[1], ink[2]))
                        .set_bg(ground);
                }
            }
        }
    }

    #[cfg(test)]
    pub fn pixels(&self) -> Vec<Px> {
        self.frame.as_ref().map_or_else(Vec::new, |f| f.px.clone())
    }

    #[cfg(test)]
    pub fn seat(&self, id: AgentId) -> Option<usize> {
        self.people.get(&id)?.desk
    }

    /// How many people are in the picture.
    #[cfg(test)]
    pub fn present(&self) -> usize {
        self.drawn.len()
    }

    /// Feet of everyone on their feet, in pixels.
    #[cfg(test)]
    pub fn standing(&self) -> Vec<(AgentId, Spot, bool)> {
        self.people
            .iter()
            .filter(|(_, w)| !w.path.is_empty() || matches!(w.goal, Goal::Board(_)))
            .map(|(id, w)| (*id, w.feet(), w.path.is_empty()))
            .collect()
    }

    /// Cell column of each character's middle, to check labels against.
    #[cfg(test)]
    pub fn columns(&self, area: Rect) -> HashMap<AgentId, u16> {
        let x = room(area).x;
        self.drawn
            .iter()
            .map(|d| (d.id, x + d.x.max(0) as u16))
            .collect()
    }
}

enum Piece {
    Desk(usize),
    Chair(usize),
    Green(i32, i32, usize),
    Sofa,
    Table(i32, i32),
    Stool(i32, i32),
    Person(usize),
}

#[allow(clippy::too_many_arguments)]
fn person(
    c: &mut Canvas,
    w: &Walker,
    a: &AgentSlot,
    model: &Model,
    p: &Palette,
    t: u64,
    selected: Option<AgentId>,
) -> Drawn {
    let (x, feet) = (w.x.round() as i32, w.y.round() as i32);
    let look = Look::of(model.slot(&model.name(a)), &a.source, p);
    let word = model.status(a).1;
    let phase = a.agent_id.raw() % 3000;
    let blink = t > 0 && (t + phase) % 3400 < 160;
    let (pose, step) = if !w.path.is_empty() {
        (w.facing, (w.walked / 4.0) as usize)
    } else {
        match w.goal {
            // Hands move for editing and commands; for reading and searching the screen does.
            Goal::Desk(_) if matches!(model.shown(a), "Editing" | "Running command") => {
                (Pose::Typing, (t / 180) as usize)
            }
            Goal::Desk(_) => (Pose::Typing, 0),
            Goal::Idle(_) => (Pose::Seated, ((t + phase) / 1400) as usize % 2),
            Goal::Table(_) => (Pose::Seated, 0),
            Goal::Board(_) => (Pose::Back, 0),
            _ => (Pose::Front, 0),
        }
    };
    let grounded = !matches!(pose, Pose::Typing | Pose::Seated);
    if grounded {
        c.shadow(x, feet, 6);
    }
    let picked = selected == Some(a.agent_id);
    let before = picked.then(|| c.px.clone());
    let top = look.draw(c, x, feet, pose, step, blink);
    if let Some(before) = before {
        outline(c, &before, (x - 8, top - 4), (x + 8, feet + 2), px(p.text));
    }
    if word == "WAITING" {
        // A raised card: "!" above the head, breathing slowly.
        let y = top - 9 + i32::from(t / 700 % 2 == 1);
        c.rect(x - 2, y, 5, 7, px(p.waiting));
        c.put(x, y + 7, px(p.waiting));
        c.rect(x, y + 1, 1, 3, px(p.deep));
        c.put(x, y + 5, px(p.deep));
    }
    Drawn {
        id: a.agent_id,
        x,
        top: if word == "WAITING" { top - 9 } else { top - 2 },
        feet,
    }
}

/// The newest hand-off still being talked over: who added the task and who claimed it.
fn hand_off(model: &Model, now: SystemTime) -> Option<[AgentId; 2]> {
    let tasks = model.board["tasks"].as_array()?;
    tasks.iter().rev().find_map(|t| {
        let claimed = now
            .duration_since(crate::board::time(&t["claimed_at"]))
            .ok()?;
        if !(AT_BOARD..AT_BOARD + AT_TABLE).contains(&claimed) {
            return None;
        }
        let from = model.named(t["added_by"].as_str()?)?.id;
        let to = model.named(t["owner"].as_str()?)?.id;
        (from != to).then_some([from, to])
    })
}

/// A few bright specks falling around someone who just completed a task.
fn confetti(c: &mut Canvas, x: i32, top: i32, p: &Palette, t: u64) {
    let inks = [p.working, p.accent, p.info, p.waiting];
    for i in 0..8 {
        let fall = (t / 110) as i32 + noise(i, 71) as i32 % 9;
        let dx = noise(i, 72) as i32 % 15 - 7;
        c.put(x + dx, top - 5 + fall % 9, px(inks[i as usize % 4]));
    }
}

/// One light pixel around everything that changed since `before`.
fn outline(c: &mut Canvas, before: &[Px], from: Spot, to: Spot, color: Px) {
    let changed: Vec<Spot> = (from.1.max(0)..to.1.min(c.h))
        .flat_map(|y| (from.0.max(0)..to.0.min(c.w)).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = (y * c.w + x) as usize;
            c.px[i] != before[i]
        })
        .collect();
    for &(x, y) in &changed {
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if !changed.contains(&(nx, ny)) {
                c.put(nx, ny, color);
            }
        }
    }
}

/// Blue and violet by turns.
fn screen_light(i: usize) -> Px {
    [hex(0x6C8CFF), hex(0xA77BFF)][(i + i / 2) % 2]
}

fn floor(c: &mut Canvas, plan: &Plan, p: &Palette) {
    let base = mix(
        mix(px(p.background), px(p.elevated), 0.55),
        px(p.accent),
        0.05,
    );
    let seam = mix(base, px(p.deep), 0.2);
    for y in plan.wall..plan.h {
        let row = (y - plan.wall) / 6;
        for x in 0..plan.w {
            let board = (x + row * 17) / 40;
            let shade = (noise(board, row) % 5) as f32 * 0.008;
            let edge = (y - plan.wall) % 6 == 5 || (x + row * 17) % 40 == 0;
            c.put(
                x,
                y,
                if edge {
                    seam
                } else {
                    mix(base, px(p.info), shade)
                },
            );
        }
    }
    // A carpet under each row of desks ties the workstations into one zone.
    let carpet = mix(base, px(p.accent), 0.13);
    let rows: std::collections::BTreeSet<i32> = plan.desks.iter().map(|d| d.1).collect();
    let right = plan.desks.iter().map(|d| d.0).max().unwrap_or(0) + plan.desk_w / 2 + 4;
    for y in rows {
        rug(
            c,
            (3, y + 10, right - 3, 15),
            carpet,
            mix(carpet, px(p.accent), 0.18),
        );
    }
    if let Some((x, y)) = plan.meeting {
        let blue = mix(base, px(p.info), 0.13);
        rug(c, (x - 20, y - 8, 41, 20), blue, mix(blue, px(p.info), 0.2));
    }
    let (x, y, w, h) = plan.lounge;
    let warm = mix(base, hex(0xC96B5A), 0.30);
    rug(
        c,
        (x, y + 7, w, h - 7),
        warm,
        mix(warm, hex(0xE0AF68), 0.35),
    );
}

fn rug(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), fill: Px, edge: Px) {
    c.rect(x + 1, y, w - 2, h, fill);
    c.rect(x, y + 1, w, h - 2, fill);
    c.rect(x + 2, y + 1, w - 4, 1, edge);
    c.rect(x + 2, y + h - 2, w - 4, 1, edge);
    c.rect(x + 1, y + 2, 1, h - 4, edge);
    c.rect(x + w - 2, y + 2, 1, h - 4, edge);
}

fn back_wall(c: &mut Canvas, plan: &Plan, p: &Palette, t: u64) {
    let wall = mix(px(p.deep), px(p.elevated), 0.45);
    let end = plan.wall;
    c.rect(0, 0, plan.w, end, wall);
    c.rect(0, 0, plan.w, 1, px(p.deep));
    c.rect(0, end - 2, plan.w, 1, mix(px(p.border), px(p.accent), 0.25));
    c.rect(0, end - 1, plan.w, 1, px(p.deep));
    for (i, dark) in [0.5, 0.3, 0.15].into_iter().enumerate() {
        for x in 0..plan.w {
            c.blend(x, end + i as i32, px(p.deep), dark);
        }
    }
    // The sign: a hexagon and the name in neon.
    let neon = px(p.accent);
    let mid = (end - 3) / 2;
    let sign = if end >= 12 { 49 } else { 0 };
    if sign > 0 {
        c.glow((sign / 2, mid + 1), (sign / 2 + 4, 9), neon, 0.22);
        for (row, (a, b)) in [(3, 3), (1, 5), (0, 6), (0, 6), (0, 6), (1, 5), (3, 3)]
            .into_iter()
            .enumerate()
        {
            let y = mid - 3 + row as i32;
            c.put(4 + a, y, neon);
            c.put(4 + b, y, neon);
        }
        c.rect(6, mid - 1, 3, 3, px(p.info));
        c.wordmark(14, mid - 2, mix(neon, [255; 3], 0.75), neon);
    }

    let (from, to) = (sign + 2, plan.board.0 - 3);
    // Beside the sign a narrow wall has no room for a window.
    let panes = ((to - from) / 23).max(i32::from(to - from >= 12));
    let each = (to - from) / panes.max(1);
    for i in 0..panes {
        let (x, w, h) = (from + i * each, each - 3, end - 5);
        c.rect(x, 1, w, h, px(p.border));
        for yy in 2..h {
            for xx in x + 1..x + w - 1 {
                if xx != x + w / 2 {
                    c.put(xx, yy, night(xx, yy - 2, h - 2, plan.w, t));
                }
            }
        }
        // Moonlight on the floor.
        for y in 0..12 {
            for xx in x + 1 - y / 3..x + w - 1 - y / 3 {
                c.blend(
                    xx,
                    end + 2 + y,
                    hex(0x7AA2F7),
                    0.07 * (1.0 - y as f32 / 12.0),
                );
            }
        }
    }
}

/// The city outside, `h` rows of it.
fn night(x: i32, y: i32, h: i32, width: i32, t: u64) -> Px {
    let sky = mix(hex(0x171A3A), hex(0x5A3F78), y as f32 / h as f32);
    let near = (x / 7, 7);
    let far = ((x + 3) / 5, 5);
    let height = |(i, salt): (i32, i32), low: i32, span: i32| {
        h * (low + (noise(i, salt) % span as u32) as i32) / 100
    };
    let up = h - y;
    if up <= height(near, 18, 42) {
        let lit = x % 7 % 2 == 1 && y % 2 == 0 && noise(x, y).is_multiple_of(3);
        // A window or two changes every few seconds.
        let on = !(noise(x * 31, y) + (t / 4000) as u32).is_multiple_of(9);
        return match (lit && on, x % 7) {
            (true, _) => [hex(0xE8B873), hex(0x8FB4FF)][(noise(y, x) % 2) as usize],
            (_, 6) => hex(0x0D0E1A),
            _ => hex(0x131526),
        };
    }
    if up <= height(far, 42, 40) {
        return if noise(x, y + 99).is_multiple_of(9) {
            hex(0x5D5B95)
        } else {
            hex(0x272850)
        };
    }
    let (mx, my) = (x - width * 11 / 20, y - h / 4);
    if mx * mx + my * my <= 7 {
        return hex(0xF1E9D2);
    }
    if noise(x, y * 7 + 3).is_multiple_of(29) {
        hex(0xA9B1D6)
    } else {
        sky
    }
}

/// The shared board on the wall: one card per task, small slips for notices.
fn noticeboard(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), model: &Model, p: &Palette) {
    c.glow(
        (x + w / 2, y + h / 2),
        (w / 2 + 8, h / 2 + 6),
        hex(0xE0AF68),
        0.22,
    );
    c.rect(x, y, w, h, WOOD_DARK);
    c.rect(x, y, w, 1, WOOD_LIT);
    c.rect(x + 1, y + 1, w - 2, h - 2, hex(0x8F6A52));
    for i in 0..w * h / 9 {
        let (dx, dy) = (noise(i, 1) as i32 & 63, noise(i, 2) as i32 & 31);
        if dx < w - 2 && dy < h - 2 {
            c.put(x + 1 + dx, y + 1 + dy, hex(0x7E5B47));
        }
    }
    let list = |key: &str| model.board[key].as_array().map_or(&[][..], Vec::as_slice);
    let cards = list("tasks").iter().rev().map(|t| {
        px(if t["done"] == true {
            p.working
        } else if t["owner"].is_string() {
            p.waiting
        } else {
            p.info
        })
    });
    let slips = list("notices").iter().rev().map(|_| hex(0xE8E4F0));
    let across = (w - 3) / 6;
    let down = ((h - 2) / 5).max(1);
    for (i, color) in cards
        .chain(slips)
        .take((across * down) as usize)
        .enumerate()
    {
        let (cx, cy) = (
            x + 2 + i as i32 % across * 6,
            y + (h / 5).min(2) + i as i32 / across * 5,
        );
        c.rect(cx, cy, 5, 4, color);
        c.rect(cx, cy + 3, 5, 1, mix(color, [20, 20, 40], 0.3));
        c.rect(cx + 1, cy + 1, 3, 1, mix(color, [20, 20, 40], 0.55));
        c.put(cx + 2, cy, hex(0xD2506A));
    }
}

fn lounge(c: &mut Canvas, plan: &Plan, p: &Palette, t: u64) {
    let (x, y, w, h) = plan.lounge;
    let hall = h > 20;
    if hall {
        art::plant(c, plan.w - 5, plan.wall + 13);
        art::lamp(c, x + 5, y + 14);
        art::plant(c, x + w - 4, y + 15);
        // A low table with something warm on it.
        let (tx, ty) = (x + w / 2, y + 22);
        c.glow((tx, ty + 3), (11, 4), [8, 8, 16], 0.5);
        c.rect(tx - 8, ty - 2, 16, 4, WOOD);
        c.rect(tx - 8, ty - 2, 16, 1, WOOD_LIT);
        c.rect(tx - 8, ty + 2, 16, 1, WOOD_DARK);
        c.rect(tx - 7, ty + 3, 1, 2, WOOD_DARK);
        c.rect(tx + 6, ty + 3, 1, 2, WOOD_DARK);
        c.rect(tx - 4, ty - 2, 2, 2, hex(0xE8E4F0));
        c.rect(tx + 1, ty - 1, 4, 2, px(p.info));
    } else {
        art::plant(c, x + w - 4, plan.h - 1);
    }
    if let Some(x) = plan.cabinets() {
        art::rack(c, x - 15, plan.wall + 13, t);
        art::rack(c, x - 3, plan.wall + 13, t + 40_000);
        art::shelf(c, x + 11, plan.wall + 13);
    }
}

fn desk(
    c: &mut Canvas,
    plan: &Plan,
    i: usize,
    who: Option<(&AgentSlot, &str)>,
    p: &Palette,
    t: u64,
) {
    let (cx, y) = plan.desks[i];
    let (w, x) = (plan.desk_w, cx - plan.desk_w / 2);
    // Desk: top, front edge, legs.
    for xx in x - 1..x + w + 1 {
        c.blend(xx, y + 15, [8, 8, 16], 0.5);
        c.blend(xx, y + 16, [8, 8, 16], 0.3);
    }
    c.rect(x, y + 7, w, 6, WOOD);
    c.rect(x, y + 7, w, 1, WOOD_LIT);
    c.rect(x, y + 12, w, 1, WOOD_LIT);
    c.rect(x, y + 13, w, 1, WOOD_DARK);
    c.rect(x, y + 14, 2, 2, WOOD_DARK);
    c.rect(x + w - 2, y + 14, 2, 2, WOOD_DARK);
    // Monitor.
    let mw = if w >= 24 { 16 } else { 14 };
    let mx = cx - mw / 2;
    c.rect(cx - 2, y + 8, 4, 1, hex(0x1B1D2B));
    c.rect(mx, y, mw, 8, hex(0x3A4163));
    c.rect(mx + 1, y + 1, mw - 2, 6, hex(0x10121D));
    if let Some((a, doing)) = who {
        // Each screen is somewhere else in its own scroll.
        let t = t + i as u64 * 7000;
        screen(c, (mx + 1, y + 1, mw - 2, 6), a, doing, p, t);
    }
    if w >= 24 {
        // A mug one side, a small plant or a lamp the other.
        c.rect(x + 1, y + 9, 2, 2, hex(0xE8E4F0));
        let side = x + w - 3;
        if i.is_multiple_of(2) {
            c.rect(side, y + 9, 2, 2, hex(0xA8604A));
            c.rect(side - 1, y + 6, 4, 3, hex(0x5FA36A));
            c.put(side, y + 5, hex(0x5FA36A));
        } else {
            c.rect(side, y + 6, 1, 5, hex(0x3A3550));
            c.rect(side - 1, y + 5, 3, 2, hex(0xFFE2A8));
            c.glow((side, y + 9), (5, 4), hex(0xFFD08A), 0.3);
        }
    }
}

/// What a monitor shows: a picture of the kind of tool in use, never its content.
fn screen(
    c: &mut Canvas,
    (x, y, w, h): (i32, i32, i32, i32),
    a: &AgentSlot,
    doing: &str,
    p: &Palette,
    t: u64,
) {
    let line = |c: &mut Canvas, row: i32, from: i32, len: i32, color: Px| {
        for dx in from..(from + len).min(w - 1) {
            c.put(x + dx, y + row, color);
        }
    };
    let roll = (t / 260) as i32;
    match doing {
        "Idle" | "Awaiting your input" => {
            c.rect(x, y, w, h, hex(0x171A2B));
            line(c, h / 2, 2, w - 4, hex(0x2C3354));
        }
        // Between two calls: a cursor waits, dots come and go.
        "Between calls" => {
            c.rect(x, y, w, h, hex(0x1B1B38));
            for dot in 0..(t / 450 % 4) as i32 {
                line(c, h / 2, 2 + dot * 3, 2, px(p.accent));
            }
        }
        "Needs approval" => {
            c.rect(x, y, w, h, mix(px(p.waiting), px(p.deep), 0.65));
        }
        "Running command" => {
            c.rect(x, y, w, h, hex(0x0D1A1C));
            for row in 0..h {
                let n = noise(row + roll, 3) as i32 & 7;
                line(c, row, 1, 2 + n, px(p.working));
            }
        }
        "Searching" => {
            c.rect(x, y, w, h, hex(0x14233A));
            for row in 0..h {
                line(c, row, 1, 5 + (noise(row, 9) as i32 & 7), hex(0x3E5F92));
            }
            line(c, roll / 2 % h, 1, w - 2, px(p.info));
        }
        "Planning" => {
            c.rect(x, y, w, h, hex(0x241D3D));
            for row in (0..h).step_by(2) {
                let done = roll / 6 % 4 > row / 2;
                c.put(x + 1, y + row, px(if done { p.working } else { p.muted }));
                line(c, row, 3, 5 + (noise(row, 5) as i32 & 3), px(p.accent));
            }
        }
        _ => {
            // Reading scrolls; editing types at a cursor.
            let editing = matches!(&a.state, ActivityState::Running { item: Some(tool) } if tool.kind == ToolKind::Edit);
            c.rect(x, y, w, h, hex(0x1B2145));
            let inks = [px(p.info), px(p.accent), px(p.waiting), px(p.secondary)];
            for row in 0..h {
                let n = if editing { row } else { row + roll / 2 };
                let indent = 1 + (noise(n, 4) as i32 & 1) * 2;
                let len = 3 + (noise(n, 6) as i32 & 7);
                line(c, row, indent, len, inks[noise(n, 8) as usize % 4]);
            }
            if editing {
                let typed = roll % (w - 2);
                line(c, h - 2, 0, w, hex(0x1B2145));
                line(c, h - 2, 1, typed, px(p.working));
                c.put(x + 1 + typed, y + h - 2, [255; 3]);
            }
        }
    }
}

/// The chair in front of a desk: only its back shows below whoever sits in it.
fn chair(c: &mut Canvas, (cx, y): Spot, taken: bool) {
    let base = y + DESK_FEET + 1;
    c.shadow(cx, base, 6);
    let top = if taken { base - 3 } else { base - 7 };
    let (fill, lit) = (hex(0x363B5C), hex(0x505785));
    c.rect(cx - 4, top, 8, base - top - 2, fill);
    c.rect(cx - 3, top - 1, 6, 1, lit);
    c.rect(cx - 4, top, 8, 1, lit);
    c.rect(cx - 1, base - 2, 2, 1, hex(0x20233A));
    c.rect(cx - 4, base - 1, 8, 1, hex(0x20233A));
}

/// Steps of routes between any two places that cross furniture away from both ends.
#[cfg(test)]
pub fn crossings(w: i32, h: i32, agents: usize) -> Vec<(Spot, Spot, Spot)> {
    let plan = Plan::new(w, h, agents).expect("room for an office");
    let mut goals: Vec<Goal> = (0..plan.desks.len()).map(Goal::Desk).collect();
    goals.extend((0..plan.idle.len()).map(Goal::Idle));
    goals.extend((0..plan.queue).map(Goal::Board));
    goals.push(Goal::Out);
    if plan.meeting.is_some() {
        goals.extend([Goal::Table(0), Goal::Table(1)]);
    }
    let feet: Vec<Spot> = goals.into_iter().map(|g| plan.feet(g)).collect();
    let mut out = Vec::new();
    for &from in &feet {
        for &to in &feet {
            for at in plan.route(from, to, &[]) {
                let far = |end: Spot| (at.0 - end.0).abs().max((at.1 - end.1).abs()) > 10;
                if at.0 > 4 && !plan.open(at.0, at.1) && far(from) && far(to) {
                    out.push((from, to, at));
                }
            }
        }
    }
    out
}
