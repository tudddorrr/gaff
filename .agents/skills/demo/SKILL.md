---
name: demo
description: Record a user flow of the app headlessly and open the video. Use when a change alters what a user sees or does, and only once the change has stopped moving.
---

# Demo

A video of the flow beats a description of it. This skill runs one flow test, keeps every screen the app shows, stitches them into a video, and opens the gallery.

## Run it once, when the work has stopped moving

Run the recording after `/review` has come back and you have applied what you accept. Not before: a recording made while a screen still moves is thrown away by the next edit.

To look at a flow while working, run `sh .agents/skills/demo/shot.sh <suite>` and read the PNGs it prints. The gallery is for the end of the work, not for looking.

## Compare what plays one role

A frame shows what no check does. Compare the parts that play one role: a title with a title, a row in one panel with a row in the next, a field with the field under it, a button with the button beside it, the two views of one pane. A size, an edge or a gap that differs is a defect the user reports back. Measure the frame, fix it, take the frame again.

After a follow-up, judge it yourself. Record again when the follow-up changes what a user sees or does. Skip it for a rename, a comment, a lint fix, or anything a reader could not notice.

Do not run it at all when the change has nothing to watch. Say so in one line.

## The flow is the test

Flows live in suites under `crates/gaff/tests/flows/`: one file per product area, holding one or more flows. Name the file after what a user does, not after the subsystem: `connect_to_server.rs`, then `write_a_document.rs`, `share_a_document.rs`, `ask_the_agent.rs`. `discovery.rs` was a bad example of this, so do not copy it. The suite files share one test binary, `main.rs`, so a check links the client once. Shared helpers sit in `tests/flows/support/mod.rs`.

```
sh .agents/skills/demo/record.sh write_a_document           # videos, no gallery
sh .agents/skills/demo/record.sh write_a_document typing    # one flow of one suite
sh .agents/skills/demo/shot.sh write_a_document             # PNGs to read, no video
sh .agents/skills/demo/demo.sh write_a_document             # videos, then the gallery
sh .agents/skills/demo/demo.sh                              # every suite
```

Each suite runs with `GAFF_DEMO_DIR` set, and every flow becomes one video. The test harness in `tests/flows/support` renders the screen after every click, key, drag and animation step, and writes a PNG only when the screen differs from the last one. `record.sh` stitches those PNGs into one video per flow: a new state holds for 600 ms, a step of an animation plays at 10 frames a second, and a long wait is cut at 1.5 s. A flow therefore reads at a human pace and still shows what moved.

`record.sh` prints the run directory, then one line per video. `shot.sh` prints the run directory, then every PNG. Both take one suite, then an optional test name filter. A flow whose test fails keeps its PNGs and makes no video: read the last one to see where it stopped.

The gallery groups flows by suite and walks all of them with the same controls. The page names the checkout it came from, `gaff` or `gaff (ticket-labels)`, in the header and the tab title, so several pages stay apart. It walks the flows with `↑`, `↓`, and the up and down arrow keys, plays at 0.25× to 1×, and shows each flow's description. It needs no server and no network.

## Write a flow

- One flow, one outcome a person can see: "the app finds the server", "the document keeps its text after a restart". Two flows in one suite means two videos.
- Name the test after that outcome, in the words a person would use: `a_new_document_opens_its_name_for_typing`, not `create_doc_rename`. The file name becomes the gallery title, so the name is what a reader meets first.
- Assert on `LabelElement` text, not on internal state. The test reads what a reader would see.
- Call `shows("…")` once per flow with one sentence on what to look for. The gallery shows it under the title. Write what the flow proves, not what it does.
- Point `Start` at a temporary directory, never the real data directory.
- When the flow needs a server, spawn the real one with `Command` and wait for `server.url`. Do not fake what the client would wait on.

## Report

Give the path and name the suite. Frames are deleted once a flow is stitched.

Record and report only the flows this change touches. When no flow shows the change, say so in one line.
