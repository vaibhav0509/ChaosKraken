# Competitor analysis: terminal-native, local-first "virtual office" for coding agents
Researched 2026-12-29, public web only.

How to read: stars are as shown on the page when read (some fetched through a summarising tool, so approximate). "n/r" = not read. "[S]" = seen only in a search-result summary, not opened (unverified). Last activity is n/r unless stated. "No replay" means the page read did not mention it, not that it is proven absent. Feature claims are READMEs' own; nothing was installed or tested.

## Verdict
The headline idea is taken. Terminal pixel office: Pixtuoid. Pixel office with agent messaging and a task-board roadmap: Pixel Agents. Pixel office with replay plus MCP to-do board: alminisl/agent-office. Cross-vendor mailbox: MCP Agent Mail. No single project found combining all of: terminal-native, replay, cross-vendor MCP board, declarative adapters. That is a combination gap, not a new category, and the search was not exhaustive.

## 1. Pixel-art offices
| Project | What / UI | License, stars | Providers | Collaboration | Replay |
|---|---|---|---|---|---|
| [Pixtuoid](https://github.com/pixtuoid/pixtuoid) | Rust terminal office, floating window; telemetry-free, local by default | MIT, 640; v0.24.0 15 Dec ([release](https://github.com/pixtuoid/pixtuoid/releases/latest), year inferred); PRs opened 28 Dec 2026 ([PRs](https://github.com/pixtuoid/pixtuoid/pulls)) | 14 listed incl. Claude Code, Codex, Copilot, opencode, OpenClaw | none found (visualiser) | none found |
| [Pixel Agents](https://github.com/pablodelucca/pixel-agents) | VS Code extension and browser app | MIT, 10.8k | Claude Code only; Codex, Gemini, Cursor planned | Pixel Office MCP: agents see, message, launch helpers. Roadmap: teams, handoffs, task board, any agent | tutorial only |
| [alminisl/agent-office](https://github.com/alminisl/agent-office) | Web, localhost | license "TBD", 11 | Claude Code | MCP: hire agents, reports, To-do/Doing/Done board | yes, last 24 h |
| [AgentDesk](https://github.com/achateigner/AgentDesk) (fork) | Desktop dock and office | MIT, 0 (fork) | Claude, Codex, Gemini; OpenCode labelled only | LAN team sharing, notes, delegation | session timeline, no replay |
| [agent-007](https://github.com/bill10/agent-007) | Web, git worktrees | MIT, 11 | Claude Code, Codex | job board ([S] says exposed by MCP; page read did not confirm) | none found |
| [alexpalyan/agent-office](https://github.com/alexpalyan/agent-office) | Go binary, local web view | MIT, 2 | Claude, Codex, Antigravity, Gemini | hire/answer/interrupt commands | none found |

Many more [S], licenses and stars n/r: [Sebaspelusa/pixel-office](https://github.com/Sebaspelusa/pixel-office) (Electron/web; OpenCode, Claude), [ailtonloures/agents-office](https://github.com/ailtonloures/agents-office), [fedevgonzalez/pixel-office](https://github.com/fedevgonzalez/pixel-office) (web, multi-PC), [KbWen/agent-virtual-office](https://github.com/KbWen/agent-virtual-office), [KalebKE/PixelOffice](https://github.com/KalebKE/PixelOffice), [claude-pixel-office](https://github.com/yigityildiz0/claude-pixel-office), [pixel-agents-standalone](https://github.com/rolandal/pixel-agents-standalone). The space is crowded.

## 2. Terminal and dashboard monitors
- [claude-squad](https://github.com/smtg-ai/claude-squad): TUI over tmux; AGPL-3.0, 9.0k; Claude, Codex, OpenCode, Amp, Gemini, Aider.
- [vibe-kanban](https://claudeskills.info/harness/vibe-kanban/) [S]: web kanban for delegating to coding agents; Apache-2.0, about 21k-28k (snapshots disagree; last update listed Apr 2026).
- [ruflo](https://github.com/ruvnet/ruflo): swarm orchestration harness; MIT, 85.6k; Claude, GPT, Gemini, Cohere, Ollama.
- [S], license/stars n/r: [tmuxcc](https://github.com/nyanko3141592/tmuxcc), [showrunner](https://github.com/Bendzae/showrunner), [agenthud](https://github.com/neochoon/agenthud), [agent-manager](https://github.com/wainmann/agent-manager) (TUI, handoffs between agents), [ccdeck](https://github.com/barganconstantin/ccdeck) and [mulmoterminal](https://github.com/receptron/mulmoterminal) (browser).

## 3. Replay and observability
- [claude-replay](https://github.com/es617/claude-replay): transcripts to self-contained HTML replay, live watch, secret redaction; MIT, 866; Claude, Cursor, Codex, Gemini, OpenCode, Kimi, Hermes. **Cross-vendor replay already exists.**
- [agents-observe](https://github.com/simple10/agents-observe): web, hooks plus SQLite, replay; MIT, 756; Claude and Codex (its own roadmap still lists Codex unchecked).
- [disler hooks observability](https://github.com/disler/claude-code-hooks-multi-agent-observability) [S]: web live event swim lanes, Claude.
- [session-observer](https://github.com/jin38324/session-observer) [S]: local web, conversation replay; Codex, Claude, Qwen.
- [claude-trace-replay](https://github.com/harrylettering/claude-trace-replay), [Claude-Replay](https://github.com/constripacity/Claude-Replay) (has a TUI) [S].
- [Langfuse Claude Code integration](https://langfuse.com/integrations/other/claude-code): Stop hook sends prompts, replies, tool calls as traces (web platform). Not local-only unless self-hosted (my inference).

## 4. Collaboration (mailbox / blackboard)
- [MCP Agent Mail (Rust)](https://github.com/Dicklesworthstone/mcp_agent_mail_rust): identities, inboxes, threads, file reservations, TUI and web UI; Claude, Codex, Gemini, Copilot, any MCP client; 359 stars; license "MIT + OpenAI/Anthropic Rider" (rider text n/r; read before reusing). Has a timeline view and message-cursor replay. The [Python original](https://github.com/Dicklesworthstone/mcp_agent_mail) is deprecated.
- [swarm-control](https://github.com/DeamonDev888/swarm-control) (persistent agents that talk to peers; [crates listing](https://crates.io/api/v1/crates?q=swarm&per_page=10)).

## 5. Native features in the CLIs
- [Claude Code agent teams](https://code.claude.com/docs/en/agent-teams): experimental, off by default; shared task list, JSON-file mailboxes, tmux/iTerm2 panes. One team per session; Claude only.
- [Claude agent view](https://code.claude.com/docs/en/agent-view) (`claude agents`): research preview; states Working / Needs input / Idle / Completed / Failed / Stopped for background sessions.
- [Claude cross-session messaging](https://code.claude.com/docs/en/cross-session-messaging): messages between your own sessions (seen via link on the agent-teams page).
- [Codex subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents): on by default; `/subagents` switches threads; no direct peer messaging described.

Vendors are absorbing single-vendor monitoring and coordination. Cross-vendor is the durable part.

## 6. Taken vs open
| Part of idea | Status |
|---|---|
| Terminal pixel office, local-first | Taken (Pixtuoid) |
| Many providers | Taken (Pixtuoid 14) |
| Cross-agent messaging/board over MCP | Taken separately (Agent Mail; Pixel Agents; alminisl) |
| Session replay | Taken outside the terminal office (claude-replay; alminisl) |
| Declarative adapters for unknown agents | Partly open. [ADHDev](https://github.com/vilmire/adhdev) [S] uses JSON provider manifests plus scripts. Pixtuoid requires Rust code per CLI. None found among pixel offices |
| Office showing the board and messages of agents from different vendors | Open in what was read |
| Scrubbable multi-agent replay inside a terminal office (who waited on whom) | Open in what was read |

Strongest wedge: replay of cross-vendor coordination, shown in the office. Cheapest route is probably contributing to or forking Pixtuoid and speaking Agent Mail or a small MCP board, rather than building a new office (my judgement). Risk: Pixtuoid or Pixel Agents could add the same.

## 7. Pixtuoid upstream
- [Open issues](https://github.com/pixtuoid/pixtuoid/issues) (3): #2717 custom display names, #1991 openclaw hermetic, #441 winit upgrade. None about replay, plugin adapters or collaboration. The 8 [open PRs](https://github.com/pixtuoid/pixtuoid/pulls) are not about these either (by title). Closed issues and Discussions not checked.
- Roadmap is a [project board](https://github.com/orgs/pixtuoid/projects/1), "the plan of record"; **its items could not be read** (page needs sign-in or did not render). Unverified whether replay etc. is planned.
- [CONTRIBUTING](https://github.com/pixtuoid/pixtuoid/blob/main/docs/CONTRIBUTING.md): welcomes themes, art polish and `Source` adapters; 11-step checklist for a new CLI (verify wire format upstream, implement trait, recorded fixtures, tests); split diffs over about 1,500 lines; contributions under the project license; no CLA/DCO or issue-first rule seen; coding agents should read AGENTS.md first.
- [AGENTS.md](https://github.com/pixtuoid/pixtuoid/blob/main/AGENTS.md): `Source` trait is "the only seam" for transcript-based CLIs; only latest CLI releases supported; fork code is not run without the owner's say-so; "no low-ROI work, no over-engineering". A declarative adapter layer would cut against the single-seam rule (my inference), so ask the maintainer first.

## 8. Name "SWARM" (not legal advice)
- "SWARM A.I.", Unanimous A.I., US reg. 5333479, class 42, listed live ([Trademarkia](https://www.trademarkia.com/swarm-a-i-87306483), [S]; direct page refused). **Main concern.**
- "SWARMAI", Swarm Digital LLC, filed 2026-02-14, AI marketing/SEO SaaS ([uspto.report](https://uspto.report/TM/99653690), [S]).
- "SWARM" stylised, SWARM Biotactics, filed 2025-11-03, covers AI and autonomous agents ([uspto.report](https://uspto.report/TM/99475696), [S]; record looks internally inconsistent).
- Docker's "SWARM FS" application abandoned 2017 ([Justia](https://trademarks.justia.com/868/52/swarm-86852213.html), [S]). Status of "Docker Swarm" as a mark: n/r, but the product name is well established.
- [OpenAI Swarm](https://github.com/openai/swarm): educational framework, superseded by the Agents SDK; no filing found.
- Packages: [crates `swarm`](https://crates.io/api/v1/crates/swarm) taken (optimiser); [npm `swarm`](https://registry.npmjs.org/swarm) taken (2014 data-sync lib); [npm `swarm-cli`](https://registry.npmjs.org/swarm-cli) taken (2016). No Homebrew core [formula](https://formulae.brew.sh/formula/swarm) or [cask](https://formulae.brew.sh/cask/swarm) named swarm (both 404); taps not checked.
- Same-space users [S]: [swarms](https://docs.swarms.world/examples/cli/multi-agent-quickstart), [claude-swarm](https://github.com/affaan-m/claude-swarm), [swarm-agent/swarm](https://github.com/swarm-agent/swarm), [agent-swarm](https://github.com/desplega-ai/agent-swarm). Claude Code also names its tmux session `claude-swarm` ([docs](https://code.claude.com/docs/en/agent-teams)).

Recommendation: do not use bare "SWARM". It is crowded, hard to search, likely weak to protect and carries confusion risk. Pick a distinctive name and have USPTO/EUIPO searched by counsel.
