# Proposed architecture

Assumes Strategy B ([audit](PIXTUOID_AUDIT.md)). Design only; nothing is implemented or measured. External facts are sourced in [PROVIDER_CAPABILITIES.md](PROVIDER_CAPABILITIES.md) and [COMPETITORS.md](COMPETITORS.md).

## Shape

One executable, no daemon at first. Three crates at most: `app` (CLI, TUI), `events` (envelope, store, adapters), and later `mcp`. Split further only when something needs it.

| Module | Responsibility | From |
|---|---|---|
| Decoders, reducer, scene | Provider events, agent state, office | `pixtuoid-core`, `pixtuoid-scene` |
| events | Envelope, provenance, append log, replay | new |
| app | TUI views, inspector, observed board, demo | new |
| adapters | TOML mapping for unknown agents | new, stage 5 |
| mcp | Collaborative board | new, stage 2 |

## Diagrams

### 1. Overall
```mermaid
flowchart LR
  A[Coding agents] -->|hooks, transcripts| C[pixtuoid-core decoders]
  X[Custom agents] -->|JSON lines| I[events: ingest]
  C --> E[Envelope + log]
  I --> E
  C --> R[Reducer] --> V[pixtuoid-scene] --> T[TUI]
  E --> P[Replay] --> R
  M[MCP board, optional] --> E
  E --> T
```

### 2. Module dependencies
```mermaid
flowchart BT
  core[pixtuoid-core] --> scene[pixtuoid-scene]
  core --> events
  events --> app
  scene --> app
  events --> mcp
```

### 3. Discovery
```mermaid
flowchart LR
  S[swarm discover] --> P[PATH lookup of known names]
  S --> D[Known config dirs exist?]
  P --> R[Result: installed, adapter, level]
  D --> R
```
No binary is executed. Version probes need consent.

### 4. Provider integration
```mermaid
flowchart TB
  K{Known to Pixtuoid?} -->|yes| N[Native: pixtuoid connect]
  K -->|no| H{Can emit JSON?}
  H -->|yes| S[Socket or JSONL, Claude-shaped or our envelope]
  H -->|log file| M[Declarative mapping]
  H -->|neither| O[Process observation only]
```

### 5. Event ingestion
```mermaid
sequenceDiagram
  participant A as Agent
  participant H as pixtuoid-hook
  participant O as Socket owner
  participant S as Our app
  A->>H: hook JSON on stdin
  H->>O: one line, bounded 200 ms
  H-->>A: exit 0 always
  O-->>S: relayed line (subscriber)
  S->>S: decode, redact, append, reduce
```

### 6. Session reconstruction
```mermaid
flowchart LR
  L[Event log] --> F[Filter session] --> R[Fresh Reducer] --> W[SceneState at time t]
  SN[Snapshot every N events] --> R
```

### 7. Agent states
The reducer owns live state. The UI labels derive from it; they add no new transitions.
```mermaid
stateDiagram-v2
  [*] --> Idle: session start
  Idle --> Working: tool or turn start
  Working --> Idle: turn end
  Working --> AwaitingApproval: permission request
  AwaitingApproval --> Working: resolved
  Idle --> Exiting: session end or process gone
  Working --> Unknown: stale, no evidence
  Unknown --> Working: new event
  Exiting --> [*]
```
Reading / Writing / Testing are tool-kind labels, shown only when the tool name supports them. Silence never means completed or blocked.

### 8. Animation
```mermaid
flowchart LR
  E[Event] --> R[Reducer state] --> S[scene pose and pathfinding] --> F[Frame]
  E -->|explicit notice| B[Walk to board]
```
Attaching late renders current state only; history is for replay.

### 9. Shared blackboard
```mermaid
flowchart LR
  AG[Agent] -->|MCP tool call| S[mcp server] --> Q[(Log, atomic claim)]
  Q --> UI[Board view]
  AG2[Other agent] -->|polls list_notices| S
```

### 10. Cross-provider collaboration
```mermaid
sequenceDiagram
  participant C as Claude Code
  participant B as Board
  participant X as Codex
  C->>B: publish contract
  Note over X: not woken: sees it when it next calls
  X->>B: list_notices
  X->>B: claim_task
  X->>B: complete_task
```

### 11. Persistence and replay
```mermaid
flowchart LR
  E[Redacted envelope] --> J[JSONL per session] --> P[Replay: read only] --> UI
  J --> D[Retention and delete]
```

### 12. Security boundaries
```mermaid
flowchart LR
  subgraph untrusted
    T[transcripts, hook payloads, notices, adapters]
  end
  T -->|size cap, schema, redact| S[Our process, same uid]
  S --> F[0600 files]
  S -. no outbound network .- N[Network]
```

## Event protocol (v1)

Wraps `AgentEvent`; does not replace it.

```json
{"v":1,"id":"…","ts":"…","received":"…","provider":"codex","session":"…","agent":"…",
 "type":"tool.started","provenance":"observed","transport":"hook","correlation":"…","payload":{}}
```

- `provenance`: observed, derived, inferred, user, simulated. Shown in the UI.
- Stage 1 types: session.started/ended, agent.spawned, tool.started/completed, turn.started/ended, approval.requested/resolved, usage.tokens. These map to existing `AgentEvent` variants.
- Later types (message, task, file, board) exist only when an adapter or the MCP board emits them. Typed payload per type; unknown types are rejected, not passed through.
- Capability per provider: supported, unsupported, unknown, unavailable, inferred. Missing tokens show `N/A`, never 0. Pixtuoid usage is "fresh tokens" (excludes cache reads), so label it that way.

## Communication visibility

| Relationship | Passive visibility |
|---|---|
| Parent → subagent | Yes where the decoder reports it |
| Agent → agent message | Not in `AgentEvent`. Claude teams and Codex expose some ([providers](PROVIDER_CAPABILITIES.md)); needs a new decoder |
| Task assignment, handoff, review | Only through the MCP board or provider task hooks |
| File overlap | Needs file paths the current events do not carry, plus git worktree resolution |

This is the weakest area. The stage 1 board shows observed activity, not conversation.

## Office, workers, personality

> Superseded 2026-12-31: the floor, sprites and walking are now Swarm's own (`office.rs`, `art.rs`); only themes still come from `pixtuoid-scene`. See PROGRESS.

Office, desks, floors, pets, themes and walking come from `pixtuoid-scene`. Roles (architect, QA, …) are **user-assigned** in config; unknown stays a generic worker. Personality is name and palette only and never touches prompts. New areas (library, test lab, board) are deferred: each needs engine changes.

## Notice board and MCP

- Mode A, observed: derived from events, read only. Stage 1.
- Mode B, collaborative: MCP tools `join_mission, list_notices, publish_notice, claim_task, complete_task` first; the rest when used. Claim is a compare-and-set on a version number.
- MCP does not wake an idle agent. The 2026-07-28 spec is stateless and deprecates sampling; Claude channels (research preview) are a vendor-specific wake path.
- Before building, evaluate [MCP Agent Mail](https://github.com/Dicklesworthstone/mcp_agent_mail_rust) as an external server to read from. Do not copy its code: its licence has a vendor rider.
- Notices are untrusted data, returned labelled as such; they grant no permissions.

## Security

Local only, no outbound calls. Metadata by default: tool name, not arguments or prompts. Redact secret patterns before writing. 0600 files, size caps, retention and delete. No chain-of-thought stored. Hooks are installed only by the user running `pixtuoid connect`. Declarative adapters map fields only: no commands, no expressions, paths limited to the declared folder, symlinks resolved. Any same-user process can write to the socket, so events are not authenticated evidence; say so in the UI docs.

## Persistence and lifecycle

JSONL per session; move to SQLite only if search or seek is measurably slow. History exists only while the app runs, apart from what transcripts allow on restart. A background collector comes with stage 4 and only if users need it. Closing the UI never affects agents. Replay reads the log and executes nothing.

## Performance targets (unmeasured)

Idle CPU < 1%, active < 5% of one core; RSS < 100 MB; ingest to frame p95 < 250 ms; seek < 500 ms at 100k events; 20 agents smooth, 50 in compact view.
