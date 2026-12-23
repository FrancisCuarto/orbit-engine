# Use your own account in the assistant

**Goal:** a person who does not program opens **Agents**, sees "Use your account" first, signs in
on the provider's own page if needed, and the Assistant works. No key, no file to edit. Pasted
keys and local models stay as they were.

## How it works

The assistant runs the program the person already has, unmodified, once per reply.

| | Claude Code | Codex |
| --- | --- | --- |
| Program | `claude -p`, streaming JSON | `codex app-server`, JSON-RPC over stdio |
| Oldest version | 2.1.248 (`--restricted`) | 0.179.0 (`isolatedDynamicTools`) |
| State | `claude auth status` | `codex login status` |
| Sign-in | `claude auth login` | `codex login` |
| The game's tools | MCP over local HTTP, served by Studio | `dynamicTools`, on the same pipe |
| Memory between replies | `--resume <session>` | the conversation is told again |

`motor-agent/src/program/` holds it: `process.rs` (start, read, end), `claude.rs`, `codex.rs`,
`bridge.rs` (the local MCP server) and `mod.rs` (find, check, sign in, and the loop that serves
one reply). It emits the same `AgentEvent`s and calls the same `ToolHost` as `run_turn`, so the
chat, the action lines, the undo group and "only you save" are the existing code.

**The open scene.** `motor-cli mcp` works on a file. Here the tools run on Studio's main thread,
on the open `EditSession`, exactly like the assistant with a key: unsaved changes included.

## Invariants, and what holds them

- **Only the game's tools.**
  - Claude Code: `--restricted` (no user, project or local settings, so no hooks and no plugins),
    `--strict-mcp-config` (no other MCP servers), `--tools ""` (no built-in tools), slash commands
    and `CLAUDE.md`/memory off, `--permission-mode dontAsk`. Its first message lists the tools and
    servers that are left: anything that is not ours, or no list, ends the reply, and until then
    no tool runs. That list leaves out Anthropic's advisor (a second model it can consult) and the
    placeholder of tool search, seen only in the request it sends: both are switched off.
  - Codex: a thread with `isolatedDynamicTools`, "without inherited instructions, MCP or built-in
    tools", and `environments: []`. Codex must confirm it before the message is sent. Requests for
    approval are always refused, and any action that is not one of our tools ends the reply. In
    OpenAI's source such a thread also leaves out the person's hooks, `notify` and plugins.
- **No credentials.** Studio never opens the programs' folders. The sign-in output (it has a
  one-time address) is thrown away. Error details go through `scrub`.
- **The bridge** listens on 127.0.0.1, on a random port, only during a reply, and needs a random
  256-bit token. The token goes in the program's environment, not in its arguments or in a file.
- **Nothing left running.** Every program is in a process group (on Windows, its process tree) and
  in a list; Stop, errors, a long silence and closing Studio kill the group. A sign-in ends only the
  program itself, because the browser it opened may be in the group. Known limits on Windows: what
  a program had started when it crashed by itself is not found, and a program installed as a `.cmd`
  is ended with all it started, even in a sign-in.
- **The UI thread never waits**: checking, signing in and replies run on their own threads.

## Provider rules (read on 2026-12-23)

- **Claude**, <https://code.claude.com/docs/en/legal-and-compliance>: "Anthropic does not permit
  third-party developers to offer Claude.ai login into their own applications, or to route requests
  through Free, Pro, Max, or Ultra plan credentials on behalf of their users." and "Nor does it
  prevent an end user from signing in to the unmodified Claude Code binary with their own Claude
  subscription". So Studio only runs the person's own Claude Code, which signs in by itself.
  The Agent SDK is not used, nor `--bare`, which turns the account sign-in off.
  - **Open point for the owner:** the same page says that "preinstalling or running Claude Code in
    your products or services (e.g. in hosted sandboxes or other agent infrastructure) requires
    agreeing to our Commercial Terms of Service", and that products "may not remove, disable, or
    restrict any authentication method built into it". `--restricted` ignores the person's settings
    file, so a key or an `apiKeyHelper` script written there is not used, and the Agents tab says so; keys and cloud providers set in
    the environment, and every sign-in kept by Claude Code, are.
- **ChatGPT**, <https://learn.chatgpt.com/docs/app-server>: "If you've built a local or open-source
  application using Codex app-server authentication, you can continue using it, though we recommend
  migrating to Sign in with ChatGPT" and "App-server authentication has never been permitted for
  commercial or hosted services." Orbit Engine is local and open source (Apache-2.0).
- **Gemini**: its CLI's terms do not allow this. Its key stays.

## Rejected

- **Agent Client Protocol.** One protocol for many agents, but each needs an adapter program that
  the person would have to install, and it gives the client file and terminal access to grant, which
  is what we must not have. Two small drivers are less code and less to install.
- **The Agent SDK**, or its private control messages on Claude Code's pipe: the first is not
  allowed with a subscription; the second is not documented for others to use.
- **A small MCP program between Claude Code and Studio** (stdio to a local socket): one more
  process to find and to end, and the socket needs the same token anyway.
- **`--safe-mode`** for Claude Code: tried, and it also drops the servers given with `--mcp-config`.
- **One long process per conversation:** faster after the first reply, but Stop could not simply end
  it, and an idle program would stay behind the whole session.
- **A private `CODEX_HOME`:** isolates too, but makes the person sign in twice.
- **Sign in with ChatGPT, without Codex.** OpenAI's recommended way, and for open-source and local
  apps it needs no agreement (each person registers the app when they sign in). It needs a
  whole OAuth client, token storage and a Responses API client, plus OpenAI's button design. It is
  the natural next step, and the only one open if Orbit Engine is ever sold or hosted.

## Tests

`FakeProgram` (feature `test-support`) is a real program that plays a script, on the three systems.
`motor-agent/tests/program_tests.rs` covers states, errors, isolation, the bridge and leftovers;
`program_closing_tests.rs`, closing Studio. Studio's tests cover the open scene, undo, Stop, new
conversation and every card in both languages. No test uses a real
account; the real Claude Code was tried by hand (see the pull request).
