# Progress

**Updated:** 2026-12-31

**Name:** ChaosKraken, tagline "Orchestrate chaos.", since 2026-12-31 (SwarmHQ for a few hours before, Swarm until then). The command is `swarm`, `kraken` or `chaoskraken`, all the same program (`src/bin`). The data folder, `agents.json` and the MCP server's name keep `swarm`, so nothing already set up breaks. The repository is to be renamed `chaoskraken`.

**Phase:** ChaosKraken is now a place to work, not only to watch: four desks that each run a real Claude Code session. That, the launcher and the board changes are on `main` (`f7be9db`) in a public repository. The SwarmHQ version of the rename is committed (`fd94e61`); the change to ChaosKraken is **not committed** yet. The licence is decided last.

## Any agent at a desk

**Done**

- A free desk opens a launcher: Claude Code, Codex CLI, or your own commands from `~/.config/swarm/agents.json` (`src/agents.rs`). Keys or a click. A file inside a project is never read, so a cloned repository cannot choose what runs.
- An agent without hooks still works: its desk says "no activity data", its terminal "activity unavailable".
- An agent that takes no session id is matched to its desk by process, if its hooks report one (`link` in `src/term.rs`). An agent it starts itself does not take its place.
- One board per Git repository instead of per exact folder (`home` in `src/board.rs`). Boards made for a subfolder before are still shown. `swarm mcp <folder>` uses exactly that folder.

**Checked**

- 31 tests, format, clippy and the release build, here and in CI on Linux and macOS (`f7be9db`).
- The real program driven by script at 160×50, 120×40 and 80×24 with a custom terminal agent: launch, typing, back to the office, quit. At 160×50 a stand-in sending real hook events was clicked in the launcher and matched to its desk.

**Not done**

- Codex is untested (not installed here). Its hooks report no process ChaosKraken can use, so it would show as a separate, outside agent.
- A matched agent is named after its provider in the office, not after its name in the launcher.

## Shared board

The audit found that the board works as storage (8 processes racing for 20 tasks: one winner each), but agents did not look at it: 0 of 3 real Claude Code sessions did with the tools alone.

**Done**

- Instructions sent when an agent connects (`INSTRUCTIONS` in `src/mcp.rs`).
- `list_board` takes `since` and returns `now`, so an agent can read only what changed.
- `add_task` takes `after`: the task cannot be claimed until those are done. The Board view shows "waits for #02".
- `release_task` opens a claimed task again.
- README, architecture and MCP guides and changelog describe this and the launcher.

**Checked**

- Three new tests, and the tool list against the instructions.
- Reviewed on 2026-12-31. One bug found and fixed: with several boards shown at once, a task could show "waits for #01" because of a task 1 in another project (`read_all` in `src/board.rs`). Only the display was wrong, not claiming.
- Three real Claude Code sessions (Sonnet, no user settings), each asked for work another agent had claimed: 3 of 3 read the board, changed nothing and said who had it. A small sample, one kind of request.

**Not checked:** agents using `since`, `after` or `release_task` on their own; two vendors on one board; "waits for" in a real terminal (a test draws it at 120×40).

**Known limits**

- Names are not verified: one client can complete or release another's task by using its name.
- An idle agent does not notice changes. A person has to prompt it.
- A released task forgets the earlier claim, in replay too.
- An older `swarm mcp` writing to the same board does not mark its changes, so `since` can miss them. Update the installed one.

## Interactive workspace

Goal: four desks you click to start or open a Claude session, its real terminal beside the office.

**Done**

- Up to four Claude Code sessions at once, each in its own terminal (`src/term.rs`). Hidden ones keep running.
- Numbered desks: click, or `←` `→` then `w`. `Ctrl+]` or a click on the office gives the keyboard back.
- `z` for full screen; below 140 columns a terminal takes the whole window while you type.
- Each session is matched to its desk by exact session id. Clicking a subagent opens its parent's terminal.
- Workers started in ChaosKraken stay at their desks when idle. Agents from outside still go to the lounge.
- "Worker N needs you" and the number of running workers in the header. ChaosKraken asks before a quit that would end sessions.
- What a terminal shows or is typed into it never reaches the log.

**Checked**

- 24 tests at that point, format, clippy, release build, here and in CI on Linux and macOS (`fdd55e5`).
- Scripted run with a stand-in `claude` at 120×40, 160×50 and 213×55: clicks, typing, switching, scrolling, an outside agent, exit and reuse of a desk, quitting while one session floods output. Done before the "stay at the desk" change, which has its own test.
- Real Claude Code: one prompt and its reply; two sessions started, matched, seated and ended. It works through cmux's `claude` wrapper.

**Bug fixed:** closing a session that was printing without pause froze ChaosKraken (macOS waits for the output to be read).

**Not checked**

- A real approval prompt, a long session with real work, scrolling a long conversation.
- Clicks and `Ctrl+]` by hand in cmux.

**Known limits**

- Claude Code takes the mouse wheel itself, so ChaosKraken passes the wheel on. Clicks are not passed on.
- Selecting text needs the terminal's modifier key.
- While a session prints without pause, ChaosKraken uses about 90% of one core.
- Mission Control does not list free desks.

**Later:** simulated terminal in the demo, clicks inside Claude, a video, Codex at a desk.

## Done in the launch pass

- **Identity:** each session has its own name, look and colour, the same in all views and in replay.
- **Office:** smaller characters, people walk around each other, zone names, blinking racks, table seats for hand-offs, a wordmark that reads SWARM.
- **Views:** new inspector, readable tool names, folded feeds, time axes, people who left, follow a task, spawn lines clear of other cards, replay timeline with playhead and marks, event stepping.
- **Small terminals:** Replay shows every demo track at 120×40 and 80×24.
- **Demo:** 88 s, four sessions, two of them Claude.
- **Launch files:** README, architecture and MCP guides, contributing guide, changelog, issue and PR templates, CI, logo, banner, social preview, screenshots, GIF.

## Bugs fixed from the last list

1. Claude notifications no longer all show as approval.
2. Replay plays `approval.resolved`.
3. A full board drops finished tasks only.
4. An unreadable board is reported, not replaced.
5. Two windows on one folder no longer log twice.
6. Hive spawn lines no longer cross cards.

Also: Replay reads the rotated log.

## Checked in the launch pass

- All views at 80×24, 100×30, 120×40 and 160×50, four of the five at 213×55, and all seven themes in the Office, as pictures from a simulated terminal.
- An isolated live run with hand-made hook events: three subagents and the real `swarm mcp` board, then the session ending, then replay of that recording. A planted command text did not reach the log.
- 24 agents at once: about 4% of one core and 11 MB (one 4-second sample).

## Also not checked

- Look and lag in a real terminal app.
- Linux by hand: only CI has run there. Any provider other than Claude Code.

## Known limits

- `↑`/`↓` can jump after sorting Mission Control. People move when the number of desks changes.
- At 80×24 the Hive's cards clip their words. At 100×30 monitors partly cover the noticeboard.
- Walkers can overlap briefly when squeezing past each other.
- Tests cover key translation and click targets, not the main loop; that was checked by script only.

## Rename and pictures (not committed)

- New name in the app (header, wall sign, quit question), README, guides, templates, hero, banner and social preview. Files in `docs/assets` keep their `swarm-` names.
- All pictures retaken from the real program. New `swarm-desks.gif`: 30 s, three desks and an approval, with a labelled stand-in for Claude Code.
- Name check: `chaoskraken` is free on crates.io, npm and Homebrew; no name servers for .com, .dev and .ai. The GitHub account `chaoskraken` is taken. `autotraderuk/chaos-kraken` is a failure-testing tool. Trademarks not checked.

## Next

1. Use it for real: one small task, an approval prompt, scrolling back, clicking between desks.
2. `docs/research` is no longer in the repository (still in its history); it stays on this Mac only. This file is still public: decide whether to keep it there.
3. Rename the repository to `chaoskraken` in its GitHub settings, then change its address in `README.md` (badge, clone, folder).
4. Upload `docs/assets/social-preview.png` in the repository settings and set the description.
5. Licence, last: MIT. The `LICENSE` file waits on this Mac, hidden from Git by `.git/info/exclude`. Then: confirm the copyright name, `git add -f LICENSE`, `license = "MIT"` in `Cargo.toml`, one line in README and the contributing guide.
6. Commit and push the rest. CI on Linux runs after a push.

**Installed on this Mac:** Rust, `pixtuoid` and `pixtuoid-hook` 0.24.0, connected to Claude Code (undo: `pixtuoid disconnect claude-code`). The installed `swarm` has the desks, the launcher and the new board tools (2026-12-31); run `cargo install --path .` again after a change.
