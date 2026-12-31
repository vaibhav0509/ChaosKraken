# Architecture decision records

All **Proposed** on 2026-12-29, pending your approval. Evidence: [audit](PIXTUOID_AUDIT.md), [architecture](ARCHITECTURE.md), [providers](PROVIDER_CAPABILITIES.md).

| # | Context | Decision | Alternatives | Trade-off | Consequence | Open question |
|---|---|---|---|---|---|---|
| 1 Reuse | Core and scene are published crates | Depend on them, pinned | Fork; copy | Own painter; 0.x breakage | Small codebase | Will upstream accept seams? |
| 2 Stack | Upstream is Rust, Ratatui 0.30, Tokio | Same versions | TypeScript TUI | Rust learning cost | No duplicate frameworks | Your Rust comfort? |
| 3 Provider abstraction | `Source` trait, const registry | Native = upstream; others = our ingest | New trait layer | Two paths | No adapter rewrite | |
| 4 Event protocol | `AgentEvent` lacks provenance, messages | Versioned envelope around it | New protocol; OTel GenAI (still Development) | A mapping layer | Stable log format | Export OTel later? |
| 5 Transport | Socket exists, hooks bounded | Reuse socket; JSONL for custom agents | HTTP; broker | Lossy if nobody listens | No claim of losslessness | Does subscription work as read? |
| 6 Persistence | No history upstream | JSONL per session | SQLite | Linear search | Simple deletion | Seek speed |
| 7 Session lifecycle | Reducer has liveness rules | Use them unchanged | Own FSM | Less control | No invented states | |
| 8 Daemon | Stage 1 needs none | Single process | Collector daemon | No history while closed | Revisit at stage 4 | Is that acceptable? |
| 9 Capabilities | Providers differ | Five-valued flags per provider | Booleans | More UI cases | `N/A`, not zero | |
| 10 Adapter format | TOML already used | TOML field maps, no code | YAML; plugins | Less expressive | Safe by construction | Which agent is the first target? |
| 11 Visual mapping | Scene maps state to pose | Reuse; add board walk only | Own animation engine | Fewer behaviours than your table | Deterministic, no LLM | Chitchat off? |
| 12 Mission grouping | Shared cwd proves nothing | Explicit: user assigns or agent joins | Auto by cwd | Manual step | No false teams | |
| 13 Board modes | Observed is not conversation | Two modes, labelled | One merged feed | More UI | Honest display | |
| 14 MCP | Cannot wake most agents | Pull-based tools; stage 2 | Own orchestrator; Agent Mail | Latency | No autonomy runtime | Build or reuse Agent Mail? |
| 15 SDK | JSON is language-independent | Documented JSON lines, one example script | TS/Python/Rust SDKs | Callers write a few lines | Nothing to version per language | |
| 16 AI-assisted adapters | High risk, low frequency | Deferred; user's own agent may draft TOML | Built-in LLM | Manual step | No model dependency | |
| 17 Security | Logs are sensitive | Metadata by default, redact, local | Full capture | Poorer replay | Safer to share | Opt-in full capture? |
| 18 Platforms | Upstream Windows is experimental | macOS first, Linux in CI, Windows later | All three now | Fewer users | Less test load | |
