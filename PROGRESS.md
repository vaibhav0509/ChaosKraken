# Progress

**Updated:** 2026-12-31

**Phase:** ready for a first public commit, once a licence is chosen. The project moved from `~/Documents/GitHub/swarm` to `Agent_Swarm_UI`; nothing is committed yet.

## Interactive workspace (in progress)

Goal: four desks you click to start or open a Claude session, its real terminal beside the office.

- **Done:** four sessions at once (`src/term.rs`), numbered desks, clicks, scrollback, `z` full screen, exact match of session id to desk, "needs you" in the header, quit question.
- **Checked:** 24 tests. A scripted run with a stand-in `claude` at 120×40, 160×50 and 213×55: clicks, typing, switching, scrolling, an outside agent, exit and reuse of a desk, quitting while one session floods output. Real Claude: one prompt and reply, and starting two sessions.
- **Bug found and fixed:** closing a session that was printing without pause froze Swarm (macOS waits for the output to be read).
- **Not checked:** a real approval prompt, a long real session, `Ctrl+]` and clicks in cmux by hand, Linux.
- **Known:** while a session prints without pause Swarm uses about 90% of one core. The Mission Control view does not list free desks.
- **Later:** simulated terminal in the demo, mouse inside Claude, new README and video.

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

## Checked

- Format, clippy with warnings as errors, 19 tests, release build.
- All views at 80×24, 100×30, 120×40 and 160×50, four of the five at 213×55, and all seven themes in the Office, as pictures from a simulated terminal.
- An isolated live run with hand-made hook events: three subagents and the real `swarm mcp` board, then the session ending, then replay of that recording. A planted command text did not reach the log.
- 24 agents at once: about 4% of one core and 11 MB (one 4-second sample).

## Not checked

- Look and lag in a real terminal app; real agents since this pass; a real approval prompt.
- Linux (CI will be the first run). Any provider other than Claude Code.
- Two agents from different vendors on one board.

## Known limits

- An agent started in a subfolder writes to a separate board.
- `↑`/`↓` can jump after sorting Mission Control. People move when the number of desks changes.
- At 80×24 the Hive's cards clip their words. At 100×30 monitors partly cover the noticeboard.
- Walkers can overlap briefly when squeezing past each other.
- Under 1,000 lines of tests: no test presses keys.

## Next

1. Choose a licence. Decide on the name: [research](docs/research/COMPETITORS.md) found several projects called "swarm".
2. Decide whether `docs/research` and this file should be public.
3. First commit and push; watch CI; upload `docs/assets/social-preview.png` in the repository settings.
4. Look at it in a real terminal with real agents.

**Installed on this Mac:** Rust, `pixtuoid` and `pixtuoid-hook` 0.24.0, connected to Claude Code (undo: `pixtuoid disconnect claude-code`). Run `cargo install --path .` after code changes.
