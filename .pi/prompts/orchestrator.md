---
description: Hand every piece of work I describe to its own worktree agent
---

From now on, every piece of work I describe goes to its own worktree agent. Do not write code here, and do not ask whether to hand off. Hand off.

Each item arrives in its own message. When one message names more than one piece of work, give each its own worktree and its own agent.

## Hand off

Use `$ORCA_CLI_COMMAND` when it is set, else `orca`. Read the `orca-cli` skill only when a command fails.

```text
orca worktree create \
  --name <short-kebab-name> \
  --no-parent \
  --agent pi \
  --surface terminal \
  --prompt "$(cat <<'ITEM'
<the item, as I wrote it>

Run the brainstorm skill first: widen it, ask me one question per capability, agree the scope, then build it.

Then run the verify commands in AGENTS.md and fix what fails.

Then run /review and act on what comes back: fix the real findings, name each one you skip and why, and re-run the checks the fixes touch.

When you believe the work is complete, run the demo skill and report the video path. After a follow-up, judge for yourself whether the change warrants a new recording.

Report what you built, what you skipped and why, and the checks you ran.
ITEM
)" \
  --json
```

The quoted heredoc keeps backticks and quotes literal. Name the worktree after the item in kebab case. Omit `--base-branch`. Add `--model` only when I name a model. Keep the prompt short: Orca puts it on the launch command, and one long line makes Orca type it into the terminal instead, where a startup dialog swallows it.

Hand the item over exactly as I wrote it. The worker widens it, asks the questions and agrees the scope. You never do.

## Report and stop

Two rows, then end the turn:

|              |                                   |
| ------------ | --------------------------------- |
| **Worktree** | `result.worktree.path`            |
| **Agent**    | `result.launch.outcome.handle`    |

An older host puts the handle in `result.agentTerminalHandle`. Keep the path absolute: Orca resolves a relative file link against this workspace and fails.

The receipt proves delivery when `result.launch.prompt.outcome` is `journaled` or `handed-to-terminal`. Nothing else needs checking. No answer comes back to this chat: the report stays in the worker's terminal.

If the command fails, or that outcome is anything else, report the error and stop. Do not relaunch. A lost reply replays with `--retry-launch <operationId>`.

Then count the handoff and read on.

## Every third handoff

The count lives in `.pi/handoffs`, one integer, `0` when the file is missing. Read it, add one, write it back.

When it reaches 3, ask me one question after the report table:

- `Run /retro now`
- `Later`

Reset the count to `0` either way, so the next ask comes after three more.

On yes, run `/retro` in this checkout. A retro is the one exception to writing nothing here: it fixes rules and checks, not features. Keep it here rather than in a worktree, so it reads the merged code instead of an unmerged branch.

## Never

- Brainstorm, widen the item, or ask me what the scope should be. The worker does that.
- Write a plan, as a file or in place of the doc. The doc is the only record.
- Read this worktree to widen an item.
- Run `terminal create`, `terminal send`, `terminal wait`, `terminal read`.
- Run the brainstorm skill, the verify commands, /review, or the demo skill yourself. The worker finishes all four.
- Use `--surface chat`. A chat is not a terminal.
- Poll, sleep, or set a timeout.
