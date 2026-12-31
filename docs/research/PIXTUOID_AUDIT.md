# Pixtuoid audit

Audited 2026-12-29: local copy `~/Documents/pixtuoid-main`, v0.24.0, no `.git` (commit unknown). Read only. **Nothing was built or run** (no Rust toolchain on this machine). Paths below are inside that folder.

## Ownership and licence

| Item | Finding | Source |
|---|---|---|
| Upstream | github.com/pixtuoid/pixtuoid, author Ivan Wang | `Cargo.toml` (`repository`, `authors`), [repo](https://github.com/pixtuoid/pixtuoid) |
| Code | MIT, "Copyright (c) 2026 Ivan Wang". Commercial use and redistribution allowed if the notice is kept | `LICENSE` |
| Dependencies | Allow-list: MIT, Apache-2.0, BSD-2/3, CC0, ISC, Unicode-3.0, Zlib; OFL-1.1 (own crates), BSL-1.0 (`xxhash-rust`) | `deny.toml` |
| Fonts | Fusion Pixel, SIL OFL 1.1: ship the notices; reserved font names apply | `crates/pixtuoid-scene/fonts/LICENSES-Fusion-Pixel/` |
| Sprites | No separate asset licence found, so the repo MIT appears to cover them (**inference**). `scripts/gen-art.py` generates part of them. Ask the maintainer before shipping them under another brand | `crates/pixtuoid-scene/sprites/` |
| Music | External crate `pixtuoid-lofi`; its licence not read directly | `Cargo.toml` |
| Trademark | No TRADEMARK or NOTICE file found. Do not use the "pixtuoid" name or logo for a derived product | repo root |

## Architecture as built

Crates (`docs/ARCHITECTURE.md`): `pixtuoid-core` (sources, decoders, reducer, no terminal deps) → `pixtuoid-scene` (render and simulation engine) → `pixtuoid` (binary) / `pixtuoid-web`; plus `pixtuoid-hook` (shim, always exits 0, send bounded to 200 ms). About 305k lines of Rust including tests. `pixtuoid-core` and `pixtuoid-scene` are [published on crates.io](https://crates.io/crates/pixtuoid-core) at 0.24.0 (checked today).

Flow: agent hook → shim → Unix socket / named pipe → per-source decoder → `AgentEvent` → `Reducer::apply` → `SceneState` → `look::render`. A transcript watcher (`JsonlWatcher`) feeds the same channel; calls seen by both merge.

## Reuse matrix

| Component | Current implementation | Files | Class | Changes needed | Effort (h) |
|---|---|---|---|---|---|
| CLI entry, lifecycle | run, floating, serve, pair, doctor, sources, connect, disconnect, setup, completions, man | `crates/pixtuoid/src/cli.rs` | NEW (own binary) | Small clap CLI | 4 |
| Provider registry | Const array of descriptors | `core/src/source/registry.rs` | REUSE | Cannot register at runtime; own adapters bypass it | 0 |
| Provider adapters | README lists 14 CLIs; some are hook-only | `core/src/source/*.rs` | REUSE | None | 0 |
| Hook install and removal | Per CLI, symlink-safe; `connect`/`disconnect` | `pixtuoid/src/install/` | REUSE via the `pixtuoid` CLI | Binary crate, not a library API | 0 |
| Session / process discovery | `setup` detects CLIs; watchers, pid probes, exit watch | `source/{first_sight,cc_probe,fd_probe,exit_watch}.rs` | REUSE | Unknown-agent discovery is new | 0 |
| Transcript parsing | Per-source decoders | `source/`, `source/jsonl` | REUSE | None | 0 |
| Socket transport | 0600 socket, 0700 dir, peer uid check in the `/tmp` fallback, 128 connections, byte cap; a second instance subscribes to the owner | `source/hook/`, `SECURITY.md` | REUSE (`HookRouter` is public) | Verify subscription in a spike | 8 |
| Event normalization | `AgentEvent`: session, tool, turn, permission, parent/child, model, usage | `source/mod.rs` | EXTEND in our layer | No message, task or file-path events in the enum | 16 |
| Deduplication, lifecycle, reducer | Call correlation, subagent scope tree, stale sweep | `core/src/state/` | REUSE | None | 0 |
| Scene, rendering, sprites, animation, movement, pathfinding, layout, themes | Complete | `pixtuoid-scene/src/` | REUSE | Notice-board furniture and "go to board" walks have no public hook that I found: upstream PR or overlay | 16–60 |
| TUI painter and panels | Half-block and image painters, dashboard, hit tests | `pixtuoid/src/{tui,panels}/` | NEW thin painter | Binary crate only | 40 |
| Demo | `Cue`/`Playhead` engine driven through the real reducer; used by the website; no CLI subcommand | `pixtuoid-scene/src/demo.rs`, `pixtuoid-web/src/script.rs` | EXTEND | Author our own cast | 8 |
| Config | TOML, format-preserving | `pixtuoid/src/config/` | NEW | Own file | 4 |
| Persistence | Only the day's counters; no event history | `pixtuoid/src/runtime/today.rs` | NEW | Event log and replay | 40 |
| Remote wire | `serve` sends an allow-listed scene over pinned TLS to paired devices | `core/src/remote.rs` | Not needed for MVP | | 0 |
| Tests | nextest, recorded fixtures, fuzz, hermetic tier | `tests/`, `fuzz/` | REUSE pattern | Own fixtures | in tasks |
| Platforms | macOS, Linux; Windows experimental | `core/src/platform`, README | REUSE | | 0 |
| Build and release | release-plz, cargo-dist style workflows, brew, npm | `.github/workflows/` | NEW (much smaller) | | 8 |

## Conflicts with your principles

- **Fabricated activity:** office chitchat shows canned speech bubbles ("LGTM!", "git push -f") between idle agents (`pixtuoid-scene/src/chitchat.rs`); pets and idle wandering are decorative. I found no config switch for chitchat. This clashes with principle 16 and needs an upstream toggle, or label it as ambience.
- **Unknown agents:** an unregistered `_pixtuoid_source` decodes as Claude-Code-shaped hooks (`decoder.rs::shared_hook_arms`), but the runtime gate then drops it because it is not connected (`runtime/gate.rs`). Read from code, not tested. A custom agent works in **our** app, which owns its gate, not in stock Pixtuoid.

## Strategy

| Criterion | A: fork | B: depend on published core + scene | C: selective copy |
|---|---|---|---|
| Effort to MVP | Low | Low–medium (own painter) | High |
| Reuse | All | Core, engine, adapters | Partial |
| Upstream compatibility | Poor over time: active repo, strict rules, 305k lines to merge | Good: version bumps | None |
| Maintainability for one person | Poor | Good | Poor |
| Independence | High | Medium: 0.x API can break, pin exact versions | High |
| Licence | Keep MIT notice | Same | Same |

**Recommendation: B.** It is Strategy B from your list, and the extraction is already done upstream. Send generic fixes (chitchat toggle, board waypoint) as upstream PRs. Fork only if a needed seam is refused. Upstream supports only the latest release of each agent CLI (`AGENTS.md`), so old CLI versions are not covered.

Decided 2026-12-29: own app with full scope ([roadmap](PLAN.md)).
