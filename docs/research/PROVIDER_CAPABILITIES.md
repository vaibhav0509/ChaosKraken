# Provider capability matrix for a passive agent observer

Access date: 2026-12-29. **V** = read on an official page or repo (via a fetch tool that summarizes pages, some truncated; re-check exact field names before coding). **S** = secondhand (third party, search snippet, or inference). **U** = unknown (not found, not the same as absent). Numbers are sources at the end.

## Identity, version, OS

| Provider | Latest seen (release pages often omit year) | OS |
|---|---|---|
| Claude Code | 2.1.358, 24 Dec V[1] | macOS 13+, Win 10 1809+, Ubuntu/Debian/Alpine V[2] |
| Codex CLI | 0.180.0, 23 Dec V[3] | macOS, Linux V[4]; Windows install command V[4] |
| OpenCode | 2.7.0, 29 Dec V[5] | macOS, Linux V[6]; Windows CLI U |
| Hermes Agent | 1.1.2, 27 Dec 2026 V[7] | Linux, macOS, Windows, WSL2, Termux V[8] |
| DeepSeek Harness (`dsh`) | 0.4.0-rc.1, 26 Dec V[9] | macOS/Windows/Linux S[45] |
| Cursor CLI, now Grok Build (`grok`) | U (2.x) V[10] | U |
| Copilot CLI | 1.0.129, 18 Dec 2026 V[11] | macOS 14+, Linux, Windows V[12] |
| Aider | PyPI 0.86.2, date U V[13]; GitHub release 0.86.0 V[14] | U |
| Goose | 1.64.0, 17 Dec V[15] | macOS, Linux, Windows V[16] |
| OpenHands | 1.60.0, 24 Dec 2026 V[17]; OpenHands-CLI unmaintained V[18] | U |
| New: Pi | 1.12.0, 25 Dec V[19] | Windows, Termux help pages V[20] |
| New: Kiro CLI | 3.14.0, 22 Dec 2026 V[21] | Windows 11 native S[22] |
| New: Antigravity CLI | U V[23] | macOS, Linux, Windows V[23] |

DeepSeek Harness exists: DeepSeek's MIT-licensed, plugin-based agent harness, a developer preview that warns of breaking changes V[24]; released August 2026 S[25].

## Hooks / events and required config

| Provider | What you can subscribe to | Config |
|---|---|---|
| Claude Code | 35 events incl. Session*, Pre/PostToolUse, Subagent*, Task*, TeammateIdle, Notification; command/http/mcp_tool/prompt/agent handlers V[26] | settings.json V[26] |
| Codex | Session*, Pre/PostToolUse, PermissionRequest, Subagent*, Pre/PostModelRequest, Stop, Interrupt V[27]; `notify` only `agent-turn-complete` V[28] | `~/.codex/hooks.json`, `.codex/hooks.json` (trusted), config.toml V[27] |
| OpenCode | JS/TS plugins V[29]; `session.idle`, `tool.execute.before/after` S[30]; HTTP API (experimental), `session.execution.*`, shell events V[31] | `.opencode/plugins/`, `~/.config/opencode/plugins/` V[29] |
| Hermes | Plugin hooks (tools, LLM, sessions, subagent_start/stop, kanban, approvals), gateway hooks, shell hooks, outbound webhooks V[32] | `~/.hermes/config.yaml`, `~/.hermes/hooks/` V[32] |
| DeepSeek | Session/agent/capability events V[33]; bridges for Claude Code and Codex hook configs S[34] | plugins |
| Grok Build | TUI: Session*, Pre/PostToolUse, Notification, Subagent*, Compact V[35] | `~/.grok/hooks/*.json`; project needs trust; also reads `.claude/settings.json`, `.cursor/hooks.json` V[35] |
| Copilot CLI | sessionStart/End, prompt, tool, agentStop, subagentStart/Stop, notification; built-in general-purpose agent emits no subagent events V[36] | `~/.copilot/hooks/`, `.github/hooks/`, reads `.claude/settings.json` V[36] |
| Aider | No hooks found; `--notifications-command` only V[37] | flag |
| Goose | Session*, UserPromptSubmit, Stop, tool, file, shell events; command type only V[38] | `~/.agents/plugins/<n>/hooks/hooks.json` V[38] |
| OpenHands | Pre/PostToolUse, UserPromptSubmit, Stop, Session* V[39] | SDK `HookConfig` V[39]; `.openhands/hooks.json` S[40] |
| Pi | Extension events: session, agent, turn, message, tool, model V[41] | TS extension |
| Kiro | PreToolUse, Stop, PostFileSave and more; command or agent actions V[42] | `.kiro/hooks/*.json`, `~/.kiro/hooks/` (V3) V[42] |
| Antigravity | SessionStart, Pre/PostToolUse, Pre/PostInvocation, Stop V[43] | `.agents/hooks.json`, `~/.gemini/config/hooks.json` V[43] |

## Session persistence and structured output

| Provider | Location / format | Structured output |
|---|---|---|
| Claude Code | `~/.claude/projects/<project>/<id>.jsonl`; entry format internal, changes between versions; 30-day default retention V[44] | `-p --output-format json/stream-json` V[44] |
| Codex | `~/.codex` (`history.jsonl`) V[28]; rollouts `sessions/YYYY/MM/DD/rollout-*.jsonl` S[46]; transcript format unstable V[27] | `codex exec --json` JSONL V[47] |
| OpenCode | `~/.local/share/opencode/opencode.db` (`OPENCODE_DB`) V[48]; schema U | HTTP API V[31]; `run --format json` S[30] |
| Hermes | `~/.hermes/state.db` SQLite WAL, per-profile DBs, schema v35 V[49] | U |
| DeepSeek | Append-only JSONL `session[.vN].jsonl[.zstd]` V[33]; under `<DSH_HOME or ~/.dsh>/sessions` S[45] | U |
| Grok Build | Auto-saved; `grok export`; path/format U V[50] | `streaming-json`, schema undocumented V[51] |
| Copilot CLI | `~/.copilot/session-state/` (`events.jsonl`), `session-store.db` V[52] | JSONL documented for `workflow run` V[53]; prompt mode U |
| Aider | `.aider.chat.history.md`, `.aider.input.history`, optional `--llm-history-file` V[37] | none found V[54] |
| Goose | `sessions.db` SQLite: `~/.local/share/goose/sessions/`, Windows `%APPDATA%\Block\goose\data\sessions\` V[16] | `--output-format json/stream-json` V[55] |
| OpenHands | SDK: `base_state.json` + one JSON file per event S[56] | `--headless --json` V[18] (deprecated CLI) |
| Pi | `~/.pi/agent/sessions/`, tree-structured V[57] | JSON event stream mode V[20] |
| Kiro | SQLite under `~/.kiro/`; cloud sessions not local V[58] | `stream-json` (V2/V3 engine) S[59] |
| Antigravity | `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl` V[43] | U |

## Visibility: subagents, tasks/messages, tool calls, tokens

| Provider | Subagents | Tasks and inter-agent messages | Tool calls | Tokens |
|---|---|---|---|---|
| Claude Code | hooks, OTel `agent_id`/`parent_agent_id` V[26][60] | Experimental teams: mailbox `~/.claude/teams/{team}/inboxes/{agent}.json`, tasks `~/.claude/tasks/{team}/`; team config removed at exit V[61] | hooks, OTel V | OTel, JSON output V[60][44] |
| Codex | hooks with `agent_transcript_path` V[27]; per-child rollout S[46] | `spawn_agent`, `send_message`, `list_agents` S[46]; may be missing from `exec --json` S[46] | hooks V[27] | OTel V[28] |
| OpenCode | child sessions (`parentID`) V[31]; background by default V[62] | child result returns as message V[31] | plugins S[30] | idle stats S[63]; API stats schema U |
| Hermes | subagent hooks V[32] | kanban hooks V[32]; `parent_session_id` documented for compression splits V[49] | hooks V | per-session/message token and cost columns V[49] |
| DeepSeek | runtime tree, providers V[33] | Agent Teams task board V[33] | session events V[65] | optional `usage` on assistant messages V[65] |
| Grok Build | child sessions, hooks V[35][64] | todo list V[50]; messaging U | hooks V | `cursor.token.usage` (Enterprise OTel) V[66] |
| Copilot CLI | hooks, linked OTel spans V[36][67] | U | hooks, `execute_tool` spans V | `gen_ai.usage.*` V[67] |
| Aider | none found | none found | history file (S) | U |
| Goose | concurrency-limited subagents V[68]; event visibility U | U | hooks V[38]; DB V[16] | DB and request logs V[16] |
| OpenHands | U | U | event files S, `tool.execute` spans V[69] | statistics in base state S[56] |
| Pi | no built-in surface found; `appendUsage` for separate-session subagents V[41] | U | events V[41] | `/session` shows usage and cost V[57] |
| Kiro | parallel/background subagents V[21] | U | hooks, `kiro.tool.call` S[70] | U |
| Antigravity | U | U | hooks V[43] | U |

## MCP client, push/wake, OpenTelemetry

| Provider | MCP client | Server push / wake | OTel |
|---|---|---|---|
| Claude Code | yes V[71] | **Yes**: channels (research preview, stdio, opt-in flag, org policy; dropped silently if not loaded) V[72]; MCP events beta, claude.ai Pro/Max/Ultra V[71]; `list_changed`, elicitation V[71]; sampling U. A channel server negotiating 2026-07-28 is not registered as a channel V[71] | Metrics, logs; traces beta. Off by default: `CLAUDE_CODE_ENABLE_TELEMETRY=1` + `OTEL_*`; content redacted by default V[60] |
| Codex | stdio, streamable HTTP V[73] | U | `[otel]` in config.toml, off by default V[28] |
| OpenCode | yes; elicitation V[74] | experimental `mcp_events` flag V[62]; sampling U | third-party plugin S[63] |
| Hermes | yes V[75] | sampling on by default; `tools/list_changed`; experimental MCP events webhook mode (public HTTPS), starts a run V[75] | third-party `hermes_otel` plugin V[76] |
| DeepSeek | client (tools only) S[34] | U | `session-telemetry-otel` plugin, feedback-only default S[77]; `DSH_TELEMETRY_MODE=DISABLED` S |
| Grok Build | yes V[78] | U | Enterprise plan only V[66] |
| Copilot CLI | yes V[53] | `mcp-sampling` approval kind S[79]; wake U | `COPILOT_OTEL_ENABLED` or OTLP endpoint; file exporter; content off by default V[67] |
| Aider | none found | none found | none found V[37] |
| Goose | extensions are MCP S[80] | sampling **conflicting**: guide says supported, Dec 2025 blog says dropped S[81][82] | `OTEL_EXPORTER_OTLP_ENDPOINT`; legacy fields may leak prompts V[68] |
| OpenHands | `mcp_config` S[56] | U | OTLP traces via env vars V[69] |
| Pi | built-in `builtin:mcp` extension V[41] | U | U |
| Kiro | yes S[59] | U | enterprise events S[70] |
| Antigravity | U | U | U |

## MCP spec and agent-to-agent messaging

- Current revision is **2026-07-28** V[83].
- Protocol sessions and `initialize` handshake removed; stateless V[84].
- `subscriptions/listen` streams only opted-in change notifications (tool/prompt/resource lists, resource subscriptions) V[84].
- Server-initiated requests replaced by multi round-trip results (`input_required`) V[84].
- **Sampling, Roots, Logging deprecated** (at least 12 months before removal) V[83][84].
- Tasks moved to an extension; polling by default, optional `notifications/tasks`; client support varies V[85].
- My inference: core MCP has no generic "wake this idle agent" or agent-to-agent message primitive. Waking relies on vendor extensions (Claude channels) or experimental events.

**A2A**: latest release 1.0.1 (May 2026) V[86]. Tasks with states, Messages, streaming, webhook push notifications; messages are explicitly not a reliable channel for critical information V[87]. None of the pages I read shows A2A support in these CLIs (not searched per provider) U.

## OpenTelemetry GenAI agent conventions

Now in `open-telemetry/semantic-conventions-genai`. All S (search snippets; direct fetch returned 404) [88]:
- Status **Development**, not stable.
- Operations `create_agent`, `invoke_agent` (model drives control flow), `invoke_workflow` (application drives); remote agents use a separate client span; `gen_ai.agent.id` conditionally required.
- An open PR proposes `gen_ai.operation.status` [89].
- Copilot CLI emits `invoke_agent`/`chat`/`execute_tool` V[67]. Claude Code uses its own `claude_code.*` names V[60]; Grok uses `cursor.*` V[66].

## Design notes for a passive observer (inference)

1. Prefer hooks and OTel; transcript formats are declared unstable by Claude Code and Codex.
2. A local OTLP receiver covers Claude, Codex, Copilot, Goose, OpenHands with env or config only, but field names differ.
3. File/SQLite watching covers zero-config cases; open databases read-only.
4. Grok, Hermes, DeepSeek, Copilot partly read or bridge Claude-style hooks, but event payloads are not identical.
5. Telemetry and hooks can carry prompts and secrets; do not persist content by default.

## Sources (all accessed 2026-12-29)

1 https://github.com/anthropics/claude-code/releases/latest
2 https://code.claude.com/docs/en/setup
3 https://github.com/openai/codex/releases/latest
4 https://github.com/openai/codex
5 https://github.com/anomalyco/opencode/releases/latest
6 https://github.com/anomalyco/opencode
7 https://github.com/NousResearch/hermes-agent/releases/latest
8 https://github.com/NousResearch/hermes-agent
9 https://github.com/deepseek-ai/deepseek-harness/releases
10 https://docs.grok.com/build/whats-new.md
11 https://github.com/github/copilot-cli/releases/latest
12 https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/install-copilot-cli
13 https://pypi.org/pypi/aider-chat/json
14 https://github.com/Aider-AI/aider/releases
15 https://github.com/aaif-goose/goose/releases/latest
16 https://goose-docs.ai/docs/guides/logs/
17 https://github.com/OpenHands/OpenHands/releases/latest
18 https://github.com/OpenHands/OpenHands-CLI
19 https://github.com/earendil-works/pi/releases/latest
20 https://docs.earendil.com/pi/latest
21 https://kiro.dev/changelog/cli/
22 https://kiro.dev/changelog/cli/2-0/
23 https://github.com/google-antigravity/antigravity-cli
24 https://github.com/deepseek-ai/deepseek-harness
25 https://www.simular.ai/articles/deepseek-harness
26 https://code.claude.com/docs/en/hooks
27 https://learn.chatgpt.com/docs/hooks
28 https://learn.chatgpt.com/docs/config-file/config-advanced
29 https://opencode.ai/docs/plugins/
30 https://gist.github.com/rstacruz/946d02757525c9a0f49b25e316fbe715 (also https://github.com/nolanmak/IntercomMCP/issues/26)
31 https://opencode.ai/docs/openapi.json and https://opencode.ai/docs/server/
32 https://hermesagent.com/docs/user-guide/features/hooks (redirected from hermes-agent.nousresearch.com)
33 https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/architecture.md
34 https://github.com/JingHao-Leon/deepseek-harness-guide
35 https://docs.grok.com/build/features/hooks.md
36 https://docs.github.com/en/copilot/reference/hooks-configuration
37 https://aider.chat/docs/config/options.html
38 https://goose-docs.ai/docs/guides/context-engineering/hooks/
39 https://docs.openhands.dev/sdk/guides/hooks
40 https://docs.openhands.dev/openhands/usage/cloud/api-reference/conversations/get-conversation-hooks
41 https://docs.earendil.com/pi/latest/extensions
42 https://kiro.dev/docs/hooks/
43 https://antigravity.google/docs/hooks
44 https://code.claude.com/docs/en/sessions
45 https://deepseek-harness.github.io/deepseek-harness/guide/python-sdk and .../guide/computer-use-mcp
46 https://github.com/openai/codex/pull/66223 and https://github.com/kronkel-dev/cvc/pull/245
47 https://learn.chatgpt.com/docs/non-interactive-mode
48 https://opencode.ai/docs/troubleshooting/
49 https://hermesagent.com/docs/developer-guide/session-storage
50 https://docs.grok.com/build/features/sessions.md
51 https://docs.grok.com/build/cli/headless-scripting
52 https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference
53 https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference
54 https://aider.chat/docs/scripting.html
55 https://goose-docs.ai/docs/guides/running-tasks/
56 https://docs.openhands.dev/sdk/guides/convo-persistence
57 https://docs.earendil.com/pi/latest/sessions
58 https://kiro.dev/docs/cli/chat/session-management/
59 https://kiro.dev/docs/cli/headless/
60 https://code.claude.com/docs/en/monitoring-usage
61 https://code.claude.com/docs/en/agent-teams
62 https://github.com/anomalyco/opencode/releases/tag/v2.3.0
63 https://github.com/DEVtheOPS/opencode-plugin-otel
64 https://docs.grok.com/build/features/subagents.md
65 https://deepseek-harness.github.io/deepseek-harness/en/reference/subsystems/session
66 https://docs.grok.com/build/agents-window/enterprise/opentelemetry-export.md
67 https://docs.github.com/en/copilot/reference/enterprise-administrators/opentelemetry-reference
68 https://goose-docs.ai/docs/guides/environment-variables/
69 https://docs.openhands.dev/sdk/guides/observability
70 https://kiro.dev/docs/enterprise/monitor-and-track/user-activity/real-time-events/
71 https://code.claude.com/docs/en/mcp
72 https://code.claude.com/docs/en/channels-reference
73 https://learn.chatgpt.com/docs/extend/mcp
74 https://opencode.ai/docs/mcp-servers/
75 https://hermesagent.com/docs/user-guide/features/mcp
76 https://hermesagent.com/docs/plugins/hermes_otel
77 https://deepseek-harness.github.io/deepseek-harness/reference/config-catalog
78 https://docs.grok.com/build/features/mcp-servers.md
79 https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference
80 https://github.com/DiamondForgeFr/moltenterm/issues/1494
81 https://goose-docs.ai/docs/guides/mcp-sampling/
82 https://goose-docs.ai/blog/2025/12/04/mcp-sampling/
83 https://modelcontextprotocol.io/specification/versioning
84 https://modelcontextprotocol.io/specification/latest/changelog
85 https://modelcontextprotocol.io/extensions/tasks/overview
86 https://github.com/a2aproject/A2A/releases/latest
87 https://a2a-protocol.org/latest/specification/
88 https://github.com/open-telemetry/semantic-conventions-genai/blob/main/docs/gen-ai/gen-ai-agent-spans.md
89 https://github.com/open-telemetry/semantic-conventions-genai/pull/829

Cursor to Grok Build rename (30 Nov 2026): S, https://better-design.com/blog/cursor-cli ; official cursor.com docs URLs redirect to docs.grok.com (observed).
