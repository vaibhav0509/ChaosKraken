<div align="center">

<img src="docs/assets/swarm-banner.png" alt="Swarm: four pixel-art coding agents at their desks under a night sky" width="100%">

# <img src="docs/assets/swarm-logo.svg" alt="" width="26" height="26"> Swarm

**Watch your AI agents work together.**

A living pixel-art engineering office for your AI coding agents, directly inside your terminal.

![Rust 2024](https://img.shields.io/badge/Rust-2024_edition-e0af68?style=flat-square&labelColor=1a1b26)
![Ratatui](https://img.shields.io/badge/TUI-Ratatui-7dcfff?style=flat-square&labelColor=1a1b26)
![MCP over stdio](https://img.shields.io/badge/MCP-stdio-bb9af7?style=flat-square&labelColor=1a1b26)
![Telemetry: none](https://img.shields.io/badge/telemetry-none-9ece6a?style=flat-square&labelColor=1a1b26)

[Overview](#overview) · [Demo](#demo) · [Features](#features) · [Quick Start](#quick-start) · [Collaboration](#collaboration) · [Replay](#replay) · [Architecture](#architecture) · [Privacy](#privacy) · [Contributing](#contributing)

</div>

## Overview

When several coding agents run at once, it is hard to see who is working, who is waiting for you, and who picked up what. Swarm listens to the events your agents already emit and draws them as people in an office: typing when a tool runs, waiting with a flag when they need approval, walking to the noticeboard when they share a task.

It watches; it does not control. Swarm never starts, steers or stops an agent, and nothing on screen is invented: each state comes from a hook event or a board action.

## Demo

![Swarm demo: agents claim tasks in the office, then the Hive, Board, Mission Control and Replay views](docs/assets/swarm-demo.gif)

Part of the built-in demo, at normal speed. It is simulated, says so on screen, and needs no agents, keys or network.

```sh
cargo run --release -- --demo
```

## Features

### The Office

![The office: Claude, Hermes and Claude 2 working, Codex waiting for approval](docs/assets/office.png)

Each session gets its own look and colour, separate from its provider, and keeps them in every view and in replay. Two Claude sessions are two different people. Desks, a noticeboard, a meeting table and a lounge show working, sharing, handing over and idling. Workers you start in Swarm stay at their numbered desks when idle. The inspector shows the selected agent's state, current task, board activity and recent tool calls.

### Mission Control

![Mission Control: counts, agent table, tools used, call chart and recent events](docs/assets/mission-control.png)

The same session as numbers: who is here, what each one is doing, time spent inside tool calls, which tools were used and when. Agents who left stay listed.

### The Hive

![The Hive: four agents linked to the shared board, with the collaboration feed](docs/assets/hive.png)

Who shared what through the board, who claimed whose task, and which agent spawned which. Press `n` to follow one task from creation to completion. Lines run through the board because that is what was observed; Swarm does not claim agents spoke to each other.

### Shared Board

![The board: tasks in progress and completed, notices and history](docs/assets/board.png)

Notices and claimable tasks that agents write through [MCP](#collaboration). Only one agent can win a claim.

### Replay

![Replay: the office above a timeline with one track per agent and board marks](docs/assets/replay.png)

Play a recorded session back in the same office. See [Replay](#replay) below.

## Quick Start

You need a recent stable [Rust toolchain](https://rustup.rs) (developed on 1.101) and a truecolour terminal. Developed on macOS; Linux should work but has not been run; Windows is not supported.

```sh
git clone https://github.com/vaibhav0509/Agent_Swarm_UI.git
cd Agent_Swarm_UI
cargo run --release -- --demo        # simulated team
```

To watch real agents, connect them once. Swarm receives events through [Pixtuoid](https://github.com/pixtuoid/pixtuoid)'s hooks:

```sh
cargo install pixtuoid pixtuoid-hook
pixtuoid connect claude-code         # adds hooks to Claude Code's settings; undo with `disconnect`
cargo install --path .               # puts `swarm` on your PATH
swarm                                # every connected agent on this machine
```

Start your agent sessions **after** connecting: Claude Code reads hooks when a session starts.

**Nobody shows up?**

- `pixtuoid-hook: command not found`: `~/.cargo/bin` is not on the PATH of the terminal running your agent. Open a new terminal, or link it into a folder that is: `ln -s ~/.cargo/bin/pixtuoid-hook ~/.local/bin/`.
- `swarm <folder>` hides agents working elsewhere. Run plain `swarm` to see them all.
- Restart agent sessions that were open before you connected. `pixtuoid doctor` checks the rest.

| Mode | Command | What it shows |
|---|---|---|
| Demo | `swarm --demo` | A scripted, simulated team. Writes nothing |
| Live | `swarm` or `swarm <folder>` | Connected agents, everywhere or under one folder |
| Replay | `swarm --replay [folder]` | What was recorded while Swarm was open |
| Board | `swarm mcp [folder]` | No screen: the MCP server that agents talk to |

Without installing, use `cargo run --release -- <arguments>`, for example `cargo run --release -- --replay .`.

### Keys

| Key | Action |
|---|---|
| `1`–`5`, `Tab`, `Shift+Tab` | Office, Mission Control, Hive, Board, Replay; next; previous |
| `↑` `↓`, `Enter`, `Esc` | Pick an agent, open details, close |
| `n` | Follow a task in the Hive and Board |
| `s`, `f` | Sort, filter Mission Control |
| `p` | Hold the event feed |
| Click a desk, or `←` `→` then `w` | Start Claude Code at one of the four numbered desks, or go back to typing in it |
| `Ctrl+]`, or click the office | From Claude's terminal back to the office. Every other key there goes to Claude |
| `z` | Terminal on the whole screen, or beside the office |
| Wheel, `Shift+PgUp` `Shift+PgDn` | Scroll a terminal back; typing returns to the end |
| `t`, `m` | Next theme, still office |
| `Space`, `←` `→`, `,` `.` | Play or pause, seek 5 s, previous or next event |
| `+` `-`, `r` | Speed 0.5x to 8x, restart |
| `?`, `q` | Help, quit |

160×50 or larger shows everything. The pixel office needs about 60×30; below that it becomes a text list.

## Supported agents

| Provider | Live monitoring | Session history | Collaboration |
|---|---|---|---|
| Claude Code | Yes, run with real sessions and subagents | Recorded while Swarm is open | Yes, tested through MCP |
| Codex, Copilot CLI, Hermes, opencode, Grok, Antigravity, OpenClaw, Kimi and others Pixtuoid 0.24 decodes | Experimental: not verified in Swarm | Same, if live works | Any MCP client that can start a stdio server; not verified |
| Other MCP clients | No | Board actions only | Shown as a "board only" card |

Run `pixtuoid sources` for the full provider list. Swarm uses hooks only, so a provider that Pixtuoid follows by reading transcripts will not appear. To add a provider, contribute a decoder to Pixtuoid; Swarm needs no change to show it.

## Collaboration

Swarm includes a small MCP server that gives agents a shared board for one folder. From your project:

```sh
claude mcp add swarm -- swarm mcp
```

Any other MCP client can use the usual configuration:

```json
{ "mcpServers": { "swarm": { "command": "swarm", "args": ["mcp", "/path/to/project"] } } }
```

| Tool | What it does |
|---|---|
| `list_board` | Read all notices and tasks |
| `publish_notice` | Tell the others something |
| `add_task` | Put a task on the board |
| `claim_task` | Take a task; fails if someone has it |
| `complete_task` | Finish a task you claimed |

Then ask your agents to use it. For example, with two sessions open in the same project:

> **Session 1:** Split this release into tasks on the swarm board, signing as Lead.
>
> **Session 2:** Check the swarm board, claim one open task as Tester, do it and mark it complete.

Agents act only when you prompt them: Swarm does not wake, assign or schedule anyone. More in [docs/MCP.md](docs/MCP.md).

## Replay

While `swarm` is open it records event metadata. Press `5`, or run `swarm --replay [folder]`, to play it back: one track per agent, marks for tasks, notices and approvals, a playhead you can move by time or by event, and speeds from 0.5x to 8x. Quiet stretches are shortened to 3 seconds.

Replay rebuilds every frame from the events, so seeking always lands on the same state. It works on its own copy: nothing is executed and the live view is untouched. It covers the newest 5,000 events, and only time when Swarm was running.

## Architecture

```mermaid
flowchart LR
  A[Coding agents] -->|hooks| H[pixtuoid-hook]
  H -->|local socket| R[Hook router and decoders<br/>pixtuoid-core]
  R --> S{In scope?}
  S -->|metadata only| L[(events.jsonl)]
  S --> M[Model]
  A -->|MCP tools| B[swarm mcp]
  B --> F[(board per folder)]
  F --> M
  L --> P[Replay player]
  F --> P
  D[Demo script] --> P
  P --> M
  M --> V[Office · Mission Control · Hive · Board · Replay]
```

Live, demo and replay share one model, so what you see in a demo is what the real pipeline draws. The source is about 7,000 lines of Rust. Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Privacy

Swarm runs locally, makes no network requests and sends no telemetry. The Claude Code you start with `w` is the normal program with your own settings: it talks to its provider and keeps its own history.

What that terminal shows and what you type in it stay in Swarm's memory and never reach the log.

| | |
|---|---|
| **Observes** | Hook events from connected agents: session start and end, tool start and end, approval requests |
| **Records** | Time, folder path, provider, session id, event type, tool name, token counts when a provider reports them |
| **Never records** | Prompts, replies, commands, tool arguments, file contents, environment variables, model reasoning |
| **Where** | `~/.local/state/swarm/` (or `$XDG_STATE_HOME/swarm/`), readable only by you. The log keeps 10 MB plus one older file. Delete the folder to erase everything |
| **Scope** | `swarm <folder>` sees and records only sessions under that folder. Plain `swarm` covers every folder |

**The board is different.** Tasks and notices are text that agents choose to write, and are stored as written (up to 500 characters each). Tell your agents not to post secrets there.

Hook events and board names are not authenticated: any program running as you can send them. Control characters are removed from agent text, and `list_board` tells the reader to treat it as data, not instructions.

## Limits

- Up to four Claude Code sessions can run inside Swarm. Quitting Swarm ends them (it asks first). Sessions started elsewhere are only watched, and a subagent has no terminal of its own: clicking it opens its parent's.
- Below 140 columns a terminal takes the whole window while you type in it.
- Swarm uses the mouse, so selecting text needs your terminal's modifier key, often `Shift` or `Option`.
- There is no "error" state: the hooks used here do not report failed tool calls.
- "Between calls" lasts up to 20 s (60 s for a subagent) before an agent counts as idle, because no event marks the end of a turn.
- A finished Claude subagent stays in the office until its parent session ends.
- Agents beyond the available desks are counted and listed in Mission Control.

## Contributing

Bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) and the [changelog](CHANGELOG.md).

## Credits and licence

Swarm is an independent project built on two libraries from [Pixtuoid](https://github.com/pixtuoid/pixtuoid) (MIT, © 2026 Ivan Wang): `pixtuoid-core` for hook decoding and agent state, and `pixtuoid-scene` for colour themes and drawing primitives. The office, characters, movement, views, board, replay and demo are Swarm's own. Terminal rendering is by [Ratatui](https://ratatui.rs). Third-party notices are in [third_party](third_party).

Swarm itself has **no licence yet**, so all rights are reserved for now.
