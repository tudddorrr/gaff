---
name: ux
description: Keep what a person sees and reads right while you build it, in a screen, a panel, a row, a menu, a control, an empty state or a label. Use before the first line of UI code, when a design feels off, and when a fix changes what a person sees.
---

# UX

A person judges the screen, not the code that drew it. This runs while you build, so the flow arrives right. `ux-review` sends a fresh agent to judge a flow that has already landed, and `demo` shows it moving.

## 1. Read the ground

- The design the work names, at its current revision: the canvas, frame or page, or the worktree or branch a screenshot came from. Draw from its measurements. Do not draw from memory, an older revision, or another worktree's theme and docs. Read it again when the work says the designs changed.
- The part that plays the same role as the one you are about to draw: the row beside it, the panel behind it, the field above it, the other view of the same pane.
- `docs/app.md` for what the window does today, including what each control does in each state.
- `AGENTS.md` for the values that are fixed, `crates/gaff/src/theme.rs` for colour and length, `crates/gaff/src/text.rs` for every word.
- `text.rs` whole when the work touches words, so one message does not read two ways.

## 2. Name what the person does

Write the states before you draw them: idle, hover, selected, focused, open, disabled, empty, one item, many, a long name, a request in flight, a request that failed. For each, name what the control shows and what a press does.

Then name every way a gesture can end: release on a row, on the header, on the page, at the window edge, Escape mid-gesture, the window losing focus. Each one ends with the control at rest.

## 3. Draw from the values

- Every length is a multiple of 4, every colour a role named in the theme, every word a message in `text.rs`.
- A thing that appears twice takes the same token both times: a menu hover and a row hover, an input and the text it replaces, a folder and a document at one level.
- A part that plays a role twice takes one size and one edge: a title with a title, a row in one panel with a row in the next, the two views of one pane.
- Align every row to one left guide, so the mark, the name and the indent share it.
- A control keeps its shape when its content changes. A caret that swaps for a spinner, a row that gains a name, a field that opens: none of them move the box the pointer is already on.

## 4. Keep the copy

- Copy is one person talking to another. The app has no intentions, and a machine the reader never chose to run stays out of the sentence.
- Name nothing the reader has not met: no trade word, no word from the code, no word the app invented.
- Shorten by cutting what the reader already knows, never by dropping a fact.
- Write a refusal, a validation line and an error as plain facts. Say what happened and what to do about it, and claim nothing the app cannot know. No joke, no "oops", no exclamation mark. "This field is required.", not "Fill this in."

`.agents/skills/ux-review/brief.md` holds the long form of these questions and the list of what to flag.

## 5. Change what the work names

- Change the property the work names and put the rest back: a size, an item, a word that was already there. "Align these" is not "make them bigger", and "more padding" is not "more gap".
- A control shows only what it can do. Draw no mark for a landing that cannot happen, and offer no affordance for an action no route answers.
- A feature ships on and in place. A switch, a flag or a popup only when the work asks for one, except a confirm before a destructive act.
- Remove a control only when the work says so. Say in one line what went and why.

## 6. Look at the frame

Take a frame with `sh .agents/skills/demo/shot.sh <suite>` and read it. `demo` says which parts to compare and what a difference between them costs.

- A Doop frame draws the traffic lights as three dots, 12 px across, at the bar's leading edge. Align a part to them by their rect in the frame.
