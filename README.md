<div align="center">

<img src="docs/assets/swarm-hero.svg" alt="ChaosKraken. Orchestrate chaos. Office: launch and interact. Mission Control: monitor activity. The Hive: visualise collaboration. Shared Board: coordinate tasks. Terminals: work concurrently. Replay: review sessions." width="100%">

# <img src="docs/assets/swarm-logo.svg" alt="" width="26" height="26"> ChaosKraken

**Orchestrate chaos.**

A terminal-native, provider-agnostic workspace where AI coding agents work, communicate and collaborate.

[![CI](https://github.com/vaibhav0509/Agent_Swarm_UI/actions/workflows/ci.yml/badge.svg)](https://github.com/vaibhav0509/Agent_Swarm_UI/actions/workflows/ci.yml)
![Rust 2024](https://img.shields.io/badge/Rust-2024_edition-e0af68?style=flat-square&labelColor=1a1b26)
![Ratatui](https://img.shields.io/badge/TUI-Ratatui-7dcfff?style=flat-square&labelColor=1a1b26)
![MCP over stdio](https://img.shields.io/badge/MCP-stdio-bb9af7?style=flat-square&labelColor=1a1b26)
![Telemetry: none](https://img.shields.io/badge/telemetry-none-9ece6a?style=flat-square&labelColor=1a1b26)

[Quick Start](#quick-start) · [Features](#features) · [Keys](#keys) · [Supported agents](#supported-agents) · [Collaboration](#collaboration) · [Architecture](#architecture) · [Privacy](#privacy) · [Limits](#limits)

</div>

## Overview

![Three agents started at numbered desks, each in its own terminal; one asks for approval and gets it](docs/assets/swarm-desks.gif)

<sub>The real program. A labelled stand-in with scripted text takes the place of Claude Code in this recording.</sub>

When several coding agents run at once, it is hard to see who is working, who is waiting for you, and who picked up what. ChaosKraken puts them in one pixel-art office:

- **Work with them.** Click a free desk to start Claude Code, or another terminal agent, in a real terminal beside the office. Run up to four and switch between them; the others keep going.
- **See who needs you.** People type when a tool runs and raise a flag when they need approval.
- **Watch the rest.** Agents you started in other terminals show up too, once [connected](#quick-start).

ChaosKraken does not answer for you: it never approves a tool, types a prompt or changes an agent's settings. Agents that you connect to the [shared board](#collaboration) are told how to use it. Nothing in the office is invented either: each state comes from a hook event or a board action.

## Demo

![ChaosKraken demo: agents claim tasks in the office, then the Hive, Board, Mission Control and Replay views](docs/assets/swarm-demo.gif)

Part of the built-in demo, at normal speed. It shows the views with a simulated team, says so on screen, and needs no agents, keys or network. Desks you can start an agent at are in live mode only.

```sh
cargo run --release -- --demo
```

## Features

### The Office

![The office: Claude, Hermes and Claude 2 working, Codex waiting for approval](docs/assets/office.png)

Each session gets its own look and colour, separate from its provider, and keeps them in every view and in replay. Two Claude sessions are two different people. Desks, a noticeboard, a meeting table and a lounge show working, sharing, handing over and idling. Workers you start in ChaosKraken stay at their numbered desks when idle. The inspector shows the selected agent's state, current task, board activity and recent tool calls.

### Terminals

![Four desks: one worker between calls, one running a command, one waiting for approval and one free, beside a terminal](docs/assets/terminals.png)

Four numbered desks each run their own agent, in the folder ChaosKraken shows (or the one you ran it from). A free desk asks which: Claude Code, Codex CLI or [one of your own](#other-agents-at-a-desk). It is the normal program with your own login and settings, including its permission prompts. The header tells you which worker needs you, `z` gives a terminal the whole screen, and ChaosKraken asks before a quit that would end sessions.

### Mission Control

![Mission Control: counts, agent table, tools used, call chart and recent events](docs/assets/mission-control.png)

The same session as numbers: who is here, what each one is doing, time spent inside tool calls, which tools were used and when. Agents who left stay listed.

### The Hive

![The Hive: four agents linked to the shared board, with the collaboration feed](docs/assets/hive.png)

Who shared what through the board, who claimed whose task, and which agent spawned which. Press `n` to follow one task from creation to completion. Lines run through the board because that is what was observed; ChaosKraken does not claim agents spoke to each other.

### Shared Board

![The board: tasks in progress and completed, notices and history](docs/assets/board.png)

Notices and claimable tasks that agents write through [MCP](#collaboration). Only one agent can win a claim.

### Replay

![Replay: the office above a timeline with one track per agent and board marks](docs/assets/replay.png)

Play a recorded session back in the same office. See [Replay](#replay) below.

## Quick Start

You need a recent stable [Rust toolchain](https://rustup.rs) (developed on 1.101) and a truecolour terminal. Developed on macOS. Linux is tested only by CI; Windows is not supported.

```sh
git clone https://github.com/vaibhav0509/Agent_Swarm_UI.git
cd Agent_Swarm_UI
cargo run --release -- --demo        # simulated team
```

To use it with Claude Code, [install Claude Code](https://code.claude.com/docs/en/setup) and connect it once. ChaosKraken receives events through [Pixtuoid](https://github.com/pixtuoid/pixtuoid)'s hooks:

```sh
cargo install pixtuoid pixtuoid-hook
pixtuoid connect claude-code         # adds hooks to Claude Code's settings; undo with `disconnect`
cargo install --path .               # puts `swarm`, `kraken` and `chaoskraken` on your PATH
cd /path/to/your/project
swarm .                              # this project; plain `swarm` shows every folder
```

Then click a free desk, or press `w`, and choose Claude Code. `Ctrl+]` brings you back to the office. Each session uses your Claude plan or API credit as usual, so four cost about as much as four anywhere else.

Start sessions in other terminals **after** connecting: Claude Code reads hooks when a session starts.

**Nobody shows up?**

- `pixtuoid-hook: command not found`: `~/.cargo/bin` is not on the PATH of the terminal running your agent. Open a new terminal, or link it into a folder that is: `ln -s ~/.cargo/bin/pixtuoid-hook ~/.local/bin/`.
- `swarm <folder>` hides agents working elsewhere. Run plain `swarm` to see them all.
- Restart agent sessions that were open before you connected. `pixtuoid doctor` checks the rest.

`swarm`, `kraken` and `chaoskraken` are the same program: use whichever you like. This page uses `swarm`.

| Mode | Command | What it shows |
|---|---|---|
| Demo | `swarm --demo` | A scripted, simulated team. Writes nothing |
| Live | `swarm` or `swarm <folder>` | Four desks to run agents at, and connected agents everywhere or under one folder |
| Replay | `swarm --replay [folder]` | What was recorded while ChaosKraken was open |
| Board | `swarm mcp [folder]` | No screen: the MCP server that agents talk to |

Without installing, use `cargo run --release -- <arguments>`, for example `cargo run --release -- --replay .`.

### Keys

**In the office**

| Key | Action |
|---|---|
| Click a desk, or `←` `→` then `w` | Choose an agent to start there, or go back to typing in it |
| `z` | Terminal on the whole screen, or beside the office |
| `1`–`5`, `Tab`, `Shift+Tab` | Office, Mission Control, Hive, Board, Replay; next; previous |
| `↑` `↓`, `Enter`, `Esc` | Pick an agent, open details, close |
| `n` | Follow a task in the Hive and Board |
| `s`, `f` | Sort, filter Mission Control |
| `p` | Hold the event feed |
| `t`, `m` | Next theme, still office |
| `?`, `q` | Help, quit |

**In a terminal**

| Key | Action |
|---|---|
| **`Ctrl+]`**, or click the office | Back to the office |
| Mouse wheel | Scrolls, or is passed to a program that scrolls itself, as Claude Code does |
| Everything else | Goes to the agent, `Esc` and `Ctrl+C` included |

**In the demo and Replay**

| Key | Action |
|---|---|
| `Space`, `←` `→`, `,` `.` | Play or pause, seek 5 s, previous or next event |
| `+` `-`, `r` | Speed 0.5x to 8x, restart |

160×50 or larger shows everything. The pixel office needs about 60×30; below that it becomes a text list. From 140 columns a terminal sits beside the office; in a narrower window it takes the whole screen while you type.

## Supported agents

| Provider | Runs at a desk | Live monitoring | Session history | Collaboration |
|---|---|---|---|---|
| Claude Code | Yes | Yes, run with real sessions and subagents | Recorded while ChaosKraken is open | Yes, tested through MCP |
| Codex CLI | In the launcher; not tested | Experimental: would show as a separate agent, not at its desk | Same, if live works | Any MCP client that can start a stdio server; not verified |
| Copilot CLI, Hermes, opencode, Grok, Antigravity, OpenClaw, Kimi and others Pixtuoid 0.24 decodes | If you [add its command](#other-agents-at-a-desk); not verified | Experimental: not verified in ChaosKraken | Same, if live works | Any MCP client that can start a stdio server; not verified |
| Other MCP clients | If it runs in a terminal | No | Board actions only | Shown as a "board only" card |

Run `pixtuoid sources` for the full provider list. ChaosKraken uses hooks only, so a provider that Pixtuoid follows by reading transcripts will not appear. To add a provider, contribute a decoder to Pixtuoid; ChaosKraken needs no change to show it.

### Other agents at a desk

List your own in `~/.config/swarm/agents.json` (or `$XDG_CONFIG_HOME/swarm/agents.json`). Any program that runs in a terminal will do:

```json
[{ "name": "My Agent", "command": "my-agent", "args": ["--fast"] }]
```

`command` is a name on your `PATH` or a full path. The file is read each time the launcher opens. ChaosKraken never reads such a file from inside a project, so a cloned repository cannot choose what runs.

An agent that sends no hook events still works: its desk says "no activity data".

## Collaboration

ChaosKraken includes a small MCP server that gives agents a shared board, one per Git repository. From your project:

```sh
claude mcp add swarm -- swarm mcp
```

Any other MCP client can use the usual configuration:

```json
{ "mcpServers": { "swarm": { "command": "swarm", "args": ["mcp", "/path/to/project"] } } }
```

| Tool | What it does |
|---|---|
| `list_board` | Read all notices and tasks, or only what changed `since` last time |
| `publish_notice` | Tell the others something |
| `add_task` | Put a task on the board, optionally `after` others |
| `claim_task` | Take a task; fails if someone has it or it waits for another |
| `release_task` | Give back a task you claimed |
| `complete_task` | Finish a task you claimed |

When an agent connects, the server tells it to look at the board before changing files and to claim what it works on. That is advice to a model, not a guarantee, so asking for it yourself is surer. For example, with two sessions open in the same project:

> **Session 1:** Split this release into tasks on the swarm board, signing as Lead.
>
> **Session 2:** Check the swarm board, claim one open task as Tester, do it and mark it complete.

Agents act only when you prompt them: ChaosKraken does not wake, assign or schedule anyone. More in [docs/MCP.md](docs/MCP.md).

## Replay

While `swarm` is open it records event metadata. Press `5`, or run `swarm --replay [folder]`, to play it back: one track per agent, marks for tasks, notices and approvals, a playhead you can move by time or by event, and speeds from 0.5x to 8x. Quiet stretches are shortened to 3 seconds.

Replay rebuilds every frame from the events, so seeking always lands on the same state. It works on its own copy: nothing is executed and the live view is untouched. It covers the newest 5,000 events, and only time when ChaosKraken was running.

## Architecture

```mermaid
flowchart LR
  A[Coding agents] -->|hooks| H[pixtuoid-hook]
  H -->|local socket| R[Hook router and decoders<br/>pixtuoid-core]
  R --> S{In scope?}
  S -->|metadata only| L[(events.jsonl)]
  S --> M[Model]
  A -->|MCP tools| B[swarm mcp]
  B --> F[(board per repository)]
  F --> M
  L --> P[Replay player]
  F --> P
  T[Four terminals<br/>in memory only] -->|run| A
  T --> V
  D[Demo script] --> P
  P --> M
  M --> V[Office · Mission Control · Hive · Board · Replay]
```

Terminals have no arrow to the log because there is none: what they show is drawn and forgotten. Live, demo and replay share one model, so what you see in a demo is what the real pipeline draws. The source is about 8,000 lines of Rust. Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Privacy

ChaosKraken runs locally, makes no network requests and sends no telemetry. An agent you start with `w` is the normal program with your own settings: it talks to its provider and keeps its own history.

What that terminal shows and what you type in it stay in ChaosKraken's memory and never reach the log.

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

- Up to four agents can run inside ChaosKraken. Quitting ChaosKraken ends them (it asks first). Sessions started elsewhere are only watched, and a subagent has no terminal of its own: clicking it opens its parent's.
- Clicks inside a terminal only select it; they do not reach the agent.
- ChaosKraken uses the mouse in live mode, so selecting text needs your terminal's modifier key, often `Shift` or `Option`.
- There is no "error" state: the hooks used here do not report failed tool calls.
- "Between calls" lasts up to 20 s (60 s for a subagent) before an agent counts as idle, because no event marks the end of a turn.
- A finished Claude subagent stays in the office until its parent session ends.
- Agents beyond the available desks are counted and listed in Mission Control.

## Contributing

Bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) and the [changelog](CHANGELOG.md).

## Credits

ChaosKraken is an independent project built on two libraries from [Pixtuoid](https://github.com/pixtuoid/pixtuoid) (MIT, © 2026 Ivan Wang): `pixtuoid-core` for hook decoding and agent state, and `pixtuoid-scene` for colour themes and drawing primitives. The office, characters, movement, views, board, replay and demo are ChaosKraken's own. The interface is built with [Ratatui](https://ratatui.rs); the terminals with [portable-pty](https://github.com/wezterm/wezterm) and [tui-term](https://github.com/a-kenji/tui-term) (both MIT). Third-party notices are in [third_party](third_party).
