# Progress

**Updated:** 2026-12-31

**Phase:** Swarm is now a place to work, not only to watch: four desks that each run a real Claude Code session. Committed and pushed to `main` (`fdd55e5`) in a public repository. No licence chosen yet.

## Interactive workspace

Goal: four desks you click to start or open a Claude session, its real terminal beside the office.

**Done**

- Up to four Claude Code sessions at once, each in its own terminal (`src/term.rs`). Hidden ones keep running.
- Numbered desks: click, or `←` `→` then `w`. `Ctrl+]` or a click on the office gives the keyboard back.
- `z` for full screen; below 140 columns a terminal takes the whole window while you type.
- Each session is matched to its desk by exact session id. Clicking a subagent opens its parent's terminal.
- Workers started in Swarm stay at their desks when idle. Agents from outside still go to the lounge.
- "Worker N needs you" and the number of running workers in the header. Swarm asks before a quit that would end sessions.
- What a terminal shows or is typed into it never reaches the log.

**Checked**

- 24 tests, format, clippy, release build, here and in CI on Linux and macOS (`fdd55e5`).
- Scripted run with a stand-in `claude` at 120×40, 160×50 and 213×55: clicks, typing, switching, scrolling, an outside agent, exit and reuse of a desk, quitting while one session floods output. Done before the "stay at the desk" change, which has its own test.
- Real Claude Code: one prompt and its reply; two sessions started, matched, seated and ended. It works through cmux's `claude` wrapper.

**Bug fixed:** closing a session that was printing without pause froze Swarm (macOS waits for the output to be read).

**Not checked**

- A real approval prompt, a long session with real work, scrolling a long conversation.
- Clicks and `Ctrl+]` by hand in cmux.

**Known limits**

- Claude Code takes the mouse wheel itself, so Swarm passes the wheel on. Clicks are not passed on.
- Selecting text needs the terminal's modifier key.
- While a session prints without pause, Swarm uses about 90% of one core.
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
- Two agents from different vendors on one board.

## Known limits

- An agent started in a subfolder writes to a separate board.
- `↑`/`↓` can jump after sorting Mission Control. People move when the number of desks changes.
- At 80×24 the Hive's cards clip their words. At 100×30 monitors partly cover the noticeboard.
- Walkers can overlap briefly when squeezing past each other.
- Tests cover key translation and click targets, not the main loop; that was checked by script only.

## Next

1. Use it for real: one small task, an approval prompt, scrolling back, clicking between desks.
2. Choose a licence. Decide on the name: [research](docs/research/COMPETITORS.md) found several projects called "swarm".
3. The repository is public, so `docs/research` and this file are too. Decide whether to keep them there.
4. Upload `docs/assets/social-preview.png` in the repository settings.
5. A demo GIF that shows the desks and terminals. The README has a new hero and one picture of them.

**Installed on this Mac:** Rust, `pixtuoid` and `pixtuoid-hook` 0.24.0, connected to Claude Code (undo: `pixtuoid disconnect claude-code`). The installed `swarm` command is still the version before the desks: run `cargo install --path .` to update it.
