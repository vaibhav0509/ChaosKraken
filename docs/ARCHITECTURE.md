# Architecture

One executable, no daemon. Everything on screen is computed from events; no view keeps its own truth.

## Layers

| Layer | Files | Job |
|---|---|---|
| Input | `main.rs`, `pixtuoid-core` | Subscribe to the hook socket, decode provider events |
| Scope and log | `record.rs` | Drop sessions outside the folder; write metadata to `events.jsonl` |
| Board | `board.rs`, `mcp.rs` | Shared tasks and notices, one locked file per repository, served over MCP |
| Terminals | `term.rs`, `agents.rs` | The programs at the desks, and which ones the launcher offers |
| Model | `model.rs`, `labels.rs` | Agent state (Pixtuoid's reducer), people, history, names for tools |
| Timelines | `replay.rs`, `demo.rs` | Turn recorded or scripted lines into the same model |
| Views | `ui.rs`, `views.rs`, `hive.rs` | Layout, inspector, Mission Control, Board, timeline, Hive |
| Office | `office.rs`, `art.rs`, `theme.rs` | Floor plan, walking, lighting, sprites, colours |

## Event log, version 1

One JSON object a line: `v`, `ts` (milliseconds), `root`, `folder`, `provider`, `session`, `agent`, `name`, `look`, `type`, `provenance`, `transport`, and where they apply `parent`, `tool`, `fresh_tokens`.

Types: `session.started`, `agent.spawned`, `session.ended`, `tool.started`, `tool.completed`, `turn.started`, `turn.ended`, `approval.requested`, `approval.resolved`, `input.requested`, `usage.tokens`.

`record.rs` builds each line field by field and never copies a tool's detail, a reason or a label, since those can hold commands or prompts. If two windows watch the same folder, one of them holds the lock and writes.

## Identity

A person is a session, not a provider. On arrival each session gets a name ("Claude", "Claude 2") and one of eight looks. Both are written to the log, so a replay shows the same person. An agent takes the name it signs the board with only when the times prove it: every action under that name fell inside a board call by that one agent. Otherwise the name gets its own "board only" card.

## State

| Shown | Means |
|---|---|
| `● WORKING` | A tool call is open (kept on screen for at least 1 s) |
| `◐ ACTIVE` | Between calls: up to 20 s, or 60 s for a subagent |
| `! WAITING` | The agent asked for approval |
| `○ IDLE` | None of these, or it is awaiting your input |

Claude Code sends one kind of notification for several things. Only messages about approval or permission count as `WAITING`; "waiting for your input" is idle; others are ignored.

## Replay

`Player` runs the timeline once to learn everyone in it, then plays it into a fresh model. Seeking backwards starts again from the first event. That model is separate from the live one. Recorded gaps over 3 s are shortened. Tests check that seeking from either direction gives the same state.

## Office

The floor plan is computed from the terminal size. Characters find routes around furniture, give way to each other, and squeeze past after 1.5 s so nobody stays stuck. Small terminals lose the meeting table first, then the second row of desks.

## Terminals

`term.rs` runs up to four programs, each in its own pseudo-terminal. A thread per session reads its output into a bounded queue, so hidden sessions keep running and a flood waits instead of filling memory. The output is parsed into a screen in memory and drawn from there: escape sequences never reach your terminal, and clipboard or title requests are ignored.

For Claude Code, Swarm picks the session id and passes it as `--session-id`. Its hooks report the same id, which ties a character to a desk. Other programs are given no id: they are matched if their hooks report a process that was started by the one at the desk. Without that, the desk shows "no activity data". Terminal content has no path to the event log.

The launcher offers two built-in programs and those in the user's own `~/.config/swarm/agents.json`. Nothing inside a project is read for this.

## Board

Every change to a board raises its `rev`, and marks the item it touched with it. `list_board` returns the current one as `now`, and with `since` only the items marked later. `after` may only name tasks that already exist, so tasks cannot wait for each other in a circle.

## Measured cost

macOS 27.3, Apple M5 Pro, release build, isolated live run, one 4-second sample each:

| Scene | CPU, one core | Memory |
|---|---|---|
| 4 agents, 160×50 | about 2% | 9 MB |
| 24 agents, 213×55 | about 4% | 11 MB |

These are the process only, not your terminal's drawing.

## Known shortcuts

- Replay reads the newest 5,000 lines and keeps them in memory.
- Two folder paths that differ only in `/` and `_` would share a board.
- A board keeps 200 notices and 200 tasks. The oldest finished task goes first; unfinished ones are never dropped.
- A released task forgets who had claimed it, on the board and in replay. Replay does not show what a task waits for.

Earlier research and planning notes are in [research](research/); they describe intentions, not the code.
