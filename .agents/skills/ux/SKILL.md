---
name: ux
description: Send a fresh agent to walk every path a person can take through a screen or flow, count what each one costs, and report back into this session. Use when a screen, flow or control has just landed and you want it judged as a person would use it, or when someone says a flow is a nightmare to use.
---

# UX study

The code review asks whether the code is right. This asks whether the thing is good to use. A fresh agent takes the whole surface apart: every control, every state, every mistake a person can make, and what each one costs in clicks, in clarity, and in taste. It reports back here.

## Run it once the flow has stopped moving

Run it after the flow works and before the demo recording: a video made before the fixes is thrown away by them.

```
sh .agents/skills/ux/run.sh
```

Say one line: the tab and the handle. Then stop. The study arrives here as a user message that starts `UX REVIEW of your work:`.

If nothing arrives, `orca terminal list --worktree active --json` finds the tab by its `ux-<short>` title. `orca terminal read --terminal <handle> --json` prints whatever it wrote, and the rest holds.

## When the study arrives

It is a review of the flow, not of the code. It needs no permission to act on.

1. Fix what is real, smallest fix that removes the friction. A finding is a claim: check it against the code and the frames before changing anything.
2. Keep the taste rules in `AGENTS.md` and `/Users/tudor/.pi/agent/taste.md`. A fix that adds a control is a cost, not a win, unless it removes two.
3. Re-run the checks the fixes touch, then the demo, so the video shows the corrected flow.
4. Answer in two parts.

`## Study` — the study verbatim, minus its first line. No trimming, no merged findings.

`## Disposition` — one row per finding, in the study's order.

| # | Verdict | Change or reason |
|---|---|---|
| 1 | fixed | `sidebar.rs:345` put Move beside Rename in the row menu |
| 4 | skipped | a drag is more code than the tree earns at this size |

Verdicts: `fixed`, `skipped`, `not an issue` (say why the study is wrong), `later` (name what unblocks it).

A finding absent from the table is one you cannot judge.

## Write a study

The brief lives in `brief.md` next to this file. Change the brief when the product changes under it: a study that asks about a flow the code no longer has wastes the agent.
