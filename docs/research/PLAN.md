# Summary, feasibility, scope and roadmap

2026-12-29. Scores and estimates are judgement, not measurement.

## Executive summary

Feasible, but much of the idea exists. [Pixtuoid](https://github.com/pixtuoid/pixtuoid) already is the terminal pixel office with 14 listed CLIs. [Pixel Agents](https://github.com/pablodelucca/pixel-agents) has agent messaging, [alminisl/agent-office](https://github.com/alminisl/agent-office) has replay and a to-do board, [claude-replay](https://github.com/es617/claude-replay) does cross-vendor replay ([full list](COMPETITORS.md)). Not found in one product: a terminal office that replays cross-vendor work and shows who waited on whom. That is the wedge; "universal agent office" is not.

"SWARM" should not be the public name: see [COMPETITORS.md §8](COMPETITORS.md).

## Score: 69/100

| Criterion | Weight | /10 | Confidence | Evidence |
|---|---|---|---|---|
| Technical feasibility | 15 | 8 | Medium | Parts exist; nothing built |
| Pixtuoid reuse | 15 | 9 | Medium | Published crates, public router |
| Developer utility | 15 | 5 | Low | No user research; Pixtuoid and native views cover "who is stuck" |
| Provider extensibility | 10 | 7 | Medium | Own gate solves unknown agents |
| Communication visibility | 10 | 4 | Medium | No message events upstream |
| Visual experience | 10 | 9 | High | Inherited |
| Portfolio demonstration | 10 | 7 | Medium | Strong demo; reviewers may ask what differs from Pixtuoid |
| Solo feasibility | 5 | 5 | Medium | Stage 1 yes; full scope is about 45 weeks |
| Affordability | 5 | 10 | High | Local only |
| Differentiation | 5 | 3 | Medium | Competitor table |

## Capability assessment

| Capability | /10 | Available / reuse | Build | Blocker, permission | Reliability | Hours |
|---|---|---|---|---|---|---|
| Passive observation | 9 | Pixtuoid core | Painter | Hook install consent | High for hooked CLIs | 60 |
| Process discovery | 5 | `setup`, probes | Unknown agents | A process is not an agent | Low for unknown | 16 |
| Native integrations | 9 | 14 CLIs | None | CLI format churn | High, latest versions only | 0 |
| Declarative adapters | 6 | None | All | Source must log something | Medium | 40 |
| Automatic generation | 3 | User's own agent | Validation | Untrusted input | Low | 60 |
| Subagent view | 8 | Parent links | Inspector | Provider coverage varies | Medium | 8 |
| Communication reconstruction | 3 | Little | Decoders | Data often absent | Low | 60 |
| Mission tracking | 5 | None | All | Needs explicit grouping | Medium if manual | 30 |
| Human-like behaviour | 9 | Scene | Board walk | Engine seam | High | 16 |
| Shared blackboard | 6 | Agent Mail to evaluate | MCP server | No wake-up | Medium | 50 |
| Cross-provider collaboration | 4 | MCP clients | Board | Agents must choose to call | Low–medium | 30 |
| Long-running monitoring | 7 | Liveness sweep | Log rotation | No collection while closed | Medium | 16 |
| Replay | 7 | Reducer, demo playhead | Log, seek, UI | Only what was recorded | High | 40 |

## Scope and order (full scope)

Own app, all of your scope, distinctive parts first. Nothing is dropped; the order changes.

| Stage | What you get | Expected h (running) |
|---|---|---|
| 1 | Live office with Pixtuoid's providers, inspector, observed board, demo | 128 |
| 2 | Shared board over MCP: agents from different vendors exchange notices and claim tasks | 198 |
| 3 | Communication graph, missions, blockers, file overlap | 268 |
| 4 | Replay of that collaboration, timeline | 313 |
| 5 | Custom and in-house agents, adapters, SDK, assisted adapters, packaging | 448 |

First release = stage 1. It is close to Pixtuoid; the difference starts at stage 2.

## Reused from Pixtuoid

| Part | How | Source |
|---|---|---|
| Provider decoders, agent state, subagent tree | `pixtuoid-core` dependency | [crate](https://crates.io/crates/pixtuoid-core) |
| Office, characters, animation, pathfinding, themes, demo engine | `pixtuoid-scene` dependency | [crate](https://crates.io/crates/pixtuoid-scene) |
| Hook shim and hook install/removal | installed `pixtuoid` / `pixtuoid-hook`, run by the user | [repo](https://github.com/pixtuoid/pixtuoid) |
| Live events | subscribe through `HookRouter` (read from code, untested) | [audit](PIXTUOID_AUDIT.md) |

New: terminal painter and panels, event log, board and MCP server, graph and missions, replay, adapters. The MIT notice and font notices must ship with the app.

## Roadmap

One person, about 10 h/week. O/E/P = optimistic / expected / pessimistic hours.

| Stage / task | Reused | New | Depends | O/E/P | Risk | Accepted when |
|---|---|---|---|---|---|---|
| 0 Research | — | these docs | — | done | — | You approve |
| 1a Spike | router, reducer | small subscriber | Rust installed | 4/8/16 | Subscription fails | Events print while Pixtuoid runs |
| 1b Foundation | core, hooks | envelope, append log, basic TUI | 1a | 30/50/90 | API gaps | Two providers visible, agents unaffected |
| 1c Office, board, demo | scene, demo | painter, inspector | 1b | 40/70/120 | Painter effort | Demo runs with no agent; every animation traces to an event |
| 2 Collaborative board | MCP SDK | server, mission id, atomic claim | 1b | 40/70/120 | Agents ignore it | Two real agents exchange a notice; one claim wins |
| 3 Collaboration views | parent links | missions, graph, file overlap | 2 | 40/70/130 | Missing data | Inferred edges visibly differ; no invented progress |
| 4 Replay | reducer | seek, timeline, controls | 1b | 25/45/80 | Determinism | Same log gives same state; nothing executes |
| 5a Universal integrations | ingest | TOML adapters, discover, example emitter | 1b | 40/60/100 | Scope | Sample agent works with no core change; bad adapter refused |
| 5b Assisted adapters | 5a | prompt and validator | 5a | 20/40/80 | Low value | No generated code runs |
| 5c Distribution | upstream patterns | packaging, docs, CI | 1c | 20/35/60 | Upkeep | Install to first worker < 60 s |

Total: **259 / 448 / 796 h**, about 26 / 45 / 80 weeks. Stages 1–2: **114 / 198 / 346 h**.

## Risks and blockers

| Risk | Impact | Mitigation |
|---|---|---|
| Upstream or Pixel Agents ships replay | Wedge gone | Reach the shared board early (stage 2) |
| 0.x crate API breaks | Rework | Pin versions; keep a thin boundary |
| Communication data unavailable | Weak graph | Do not promise it; board in stage 2 |
| Provider format churn | Broken view | Rely on upstream adapters |
| Vendors' native multi-agent views | Less demand | Stay cross-vendor |
| Transcripts hold secrets | Leak through replay or export | Metadata only, redact |
| Rust not installed here | Blocks stage 1a | Install rustup on approval |

## Strategy

Own app with full scope, depending on the published Pixtuoid crates rather than forking. Start with the 8 h spike. Send generic seams upstream as PRs; fork only if a needed one is refused.

## Questions for you

1. Is this mainly a daily tool or a portfolio project?
2. May this touch work code or transcripts? Keep it on personal projects unless your employer allows it.
3. Which unknown/in-house agent is the first custom target, if any?
4. How many hours a week do you really have?
