---
name: brainstorm
description: Widen a piece of work before any code is written, agree the scope one capability at a time, then build it. Use when the user names something to build, such as a feature, a screen, a route, or "can you add ...".
---

# Scope brainstorm

The first sentence names one idea. The work has room for five. Agree which ones before a line of code is written.

## 1. Read the ground

- The files the work touches, end to end.
- What sits next door: existing helpers, routes, components. Reuse beats new code.
- What the repo already promises in `AGENTS.md`.

A capability the code already answers is not a candidate. Drop it.

If the repo has a remote, fetch and fast-forward first, so an item that landed since is in the tree.

## 2. Go wide

List every capability a person or an API caller could then reach. One thing per line, in the words of the user, not of the code. Up to 10.

Cover both sides:

- the screen: what the user does with mouse and keyboard, and what they see before and after
- the request: which method, which path, which fields, which answer, which refusal

Stay on what a caller can reach. History rows, live updates, migrations, and tests grow out of the agreed lines. They are not capabilities.

Filter nothing here. A wild list gives the questions something to cut.

## 3. Ask, one capability at a time

One question per line of the list, naming the capability. Four options, single select, in this order:

1. The recommended build, labelled `(Recommended)`, saying what the user gets and what it costs.
2. A second way to build it, with its cost.
3. A third way, or nothing at all when only two ways are real.
4. `Skip this`.

Every option states its cost. Name the trade-off: "sort by position" costs nothing, "drag to reorder" costs a request, an optimistic order and a new control.

`ask_user_question` takes four questions per call, so send the list four at a time and call again until every line is in, out, or later. "Later" is an answer.

Never drop an idea in silence. If it is not a question, it is not cut.

## 4. Write it down, then build

The doc is the only record: no plan, no note, no changelog.

If the repo keeps feature docs under `docs/`, read the one for this area whole before the first line of code. Put the agreed lines under "How it works" and "Rules", move every cut into "Not now" with the reason it lost, and delete every line this item makes untrue. If there is no doc, write one from what the repo already answers, then add this item.

An item with no product meaning, such as a rename or a folder split, gets no doc. Say so in one line, and build it.

Say the agreed scope back in one paragraph, then build it and write the doc in the same change, so the two never disagree.

When the agreed scope changes what a person sees, run the `doop-design` skill before the first line of UI code. Agree the canvas page and a direction first, then build from the frame.

Then run the verify commands in `AGENTS.md` and fix what fails. Report any check you could not run.
