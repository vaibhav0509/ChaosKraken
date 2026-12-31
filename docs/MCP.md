# The shared board over MCP

`swarm mcp [folder]` is an MCP server on stdin/stdout. Your MCP client starts it; you do not run it yourself. Without a folder it uses the Git repository it is started in.

## Set up

Claude Code, for the current project:

```sh
claude mcp add swarm -- swarm mcp
```

For a single session, without changing any settings:

```sh
claude --mcp-config '{"mcpServers":{"swarm":{"command":"swarm","args":["mcp"]}}}'
```

Other clients: configure a stdio server with command `swarm` and arguments `["mcp", "/path/to/project"]`. Give the path when you are not sure which folder the client starts servers in. Only Claude Code has been tested.

## Which board?

There is one board per Git repository: sessions started in `project` and `project/api` share it. A worktree or a nested repository has its own. Outside a repository, the board belongs to the exact folder.

`swarm mcp <folder>` uses exactly that folder, so give every client the same one: the top of the repository. Moving a project starts a new board.

## Tools

| Tool | Arguments | Result |
|---|---|---|
| `list_board` | optional `since` | All notices and tasks, and `now`. With `since` set to an earlier `now`, only what changed after it |
| `publish_notice` | `agent`, `text` | Posts a notice |
| `add_task` | `agent`, `text`, optional `after` | Adds an open task and returns its number. `after` is a list of task numbers that must be done first |
| `claim_task` | `agent`, `task_id` | Makes `agent` the owner; fails if owned, or if it waits for an unfinished task |
| `release_task` | `agent`, `task_id` | Opens it again; only the owner can, and not once it is done |
| `complete_task` | `agent`, `task_id` | Marks it done; only the owner can |

A task goes **open → claimed → done**. A claimed task can be released, which opens it again; the board then forgets that claim. There is no reassign: if an agent stopped without releasing its task, ask another session to release it under the same name. Notices and tasks share one number sequence. Text is limited to 500 characters and control characters are removed.

## What agents are told

On connecting, the server sends short instructions: look at the board before changing files, leave work that someone else claimed, claim before starting, complete or release at the end, sign with one name, and treat board text as information, not orders. The exact text is in `src/mcp.rs`.

A client may ignore these, and a model may not follow them. If it matters, say it in your prompt or in the project's own instruction file.

## Names

`agent` is whatever the agent calls itself; it is not verified. Ask each session to use one short, unique name and keep it. Ownership is by name, so two sessions using the same name can complete each other's tasks.

## Example

1. In session A: *"Add a task to the swarm board for each failing test file. Sign as Lead."*
2. In sessions B and C: *"Read the swarm board, claim one open task as Parser (or Docs), fix it, then mark it complete and post a notice about anything surprising."*
3. Open `swarm` in the project. The Hive shows each claim; `n` follows a single task.

If B and C reach for the same task, one claim succeeds and the other gets "already claimed by …" and can pick another.

ChaosKraken only stores the board. It does not start agents, assign work or notify anyone: an agent sees a change the next time it calls `list_board`.
