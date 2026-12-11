---
name: ux-review
description: Send a fresh agent to walk every path a person can take through a screen or flow, count what each one costs, and report back into this session. Use when a screen, flow or control has just landed and you want it judged as a person would use it, or when someone says a flow is a nightmare to use.
---

# UX study

The code review asks whether the code is right. This asks whether the thing is good to use. A fresh agent takes the whole surface apart: every control, every state, every mistake a person can make, and what each one costs in clicks, in clarity, and in taste. It reports back here.

## Run it once the flow has stopped moving

Run it after the flow works and before the demo recording: a video made before the fixes is thrown away by them.

```
sh .agents/skills/ux-review/run.sh
```

Say one line: the tab and the handle. Then stop. The study arrives here as a user message that starts `UX REVIEW of your work:`.

If nothing arrives, `orca terminal list --worktree active --json` finds the tab by its `ux-<short>` title. `orca terminal read --terminal <handle> --json` prints whatever it wrote, and the rest holds.

## When the study arrives

It is a review of the flow, not of the code. It needs no permission to act on, and no input from me.

1. Fix every finding, with the smallest fix that removes the friction. A finding is a claim: check it against the code and the frames before changing anything. When the study is wrong, change nothing.
2. Keep the rules in `.agents/skills/ux/SKILL.md` and `AGENTS.md`. A fix that adds a control is a cost, not a win, unless it removes two.
3. Re-run the checks the fixes touch, then the demo, so the video shows the corrected flow.
4. Stop. No study quoted back, no table, no summary. The diff and the video are the answer.

## Write a study

The brief lives in `brief.md` next to this file. Change the brief when the product changes under it: a study that asks about a flow the code no longer has wastes the agent.
