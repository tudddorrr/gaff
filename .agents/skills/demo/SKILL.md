---
name: demo
description: Record a user flow of the app headlessly and open the video. Use when a change alters what a user sees or does, and only once the change has stopped moving.
---

# Demo

A video of the flow beats a description of it. This skill runs one flow test, keeps every frame it rendered, and opens the video.

## Run it once, when the work has stopped moving

Run it after `/review` has come back and you have applied what you accept. Not before: a recording made while a screen still moves is thrown away by the next edit.

To look at one frame while working, run the suite on its own with `GAFF_DEMO_DIR=/tmp/frames cargo test -p gaff --test <suite>` and read the PNGs. The gallery is for the end of the work, not for looking.

After a follow-up, judge it yourself. Record again when the follow-up changes what a user sees or does. Skip it for a rename, a comment, a lint fix, or anything a reader could not notice.

Do not run it at all when the change has nothing to watch. Say so in one line.

## The flow is the test

Flows live in suites under `crates/gaff/tests/`: one file per product area, holding one or more flows. Name the file after what a user does, not after the subsystem: `connect_to_server.rs`, then `write_a_document.rs`, `share_a_document.rs`, `ask_the_agent.rs`. `discovery.rs` was a bad example of this, so do not copy it. Shared helpers sit in `tests/support/mod.rs`.

```
sh .agents/skills/demo/demo.sh connect_to_server
sh .agents/skills/demo/demo.sh connect_to_server write_a_document   # several suites, one page
sh .agents/skills/demo/demo.sh                           # every suite
```

Each suite runs with `GAFF_DEMO_DIR` set, and every flow becomes one video. The gallery groups them by suite and walks all of them with the same controls.

The page names the checkout it came from, `gaff` or `gaff (ticket-labels)`, in the header and the tab title, so several pages stay apart. Each flow lists under its suite, so a page that spans several areas still reads in order. It walks the flows with `‹`, `›`, and the arrow keys, plays at 0.25× to 1×, and shows each flow's description. It needs no server and no network.

## Write a flow

- One flow, one outcome a person can see: "the app finds the server", "the document keeps its text after a restart". Two flows in one suite means two videos.
- Name the test after that outcome, in the words a person would use: `a_new_document_opens_its_name_for_typing`, not `create_doc_rename`. The file name becomes the gallery title, so the name is what a reader meets first.
- Assert on `LabelElement` text, not on internal state. The test reads what a reader would see.
- Call `shot()` after each visible step. It numbers frames per flow and does nothing unless the demo script set the directory.
- Call `shows("…")` once per flow with one sentence on what to look for. The gallery shows it under the title. Write what the flow proves, not what it does.
- Point `Start` at a temporary directory, never the real data directory.
- When the flow needs a server, spawn the real one with `Command` and wait for `server.url`. Do not fake what the client would wait on.

## Report

Give the paths and name the suite. Frames are deleted once a flow is stitched. A failing flow keeps its frames and produces no video, because the script stops before stitching: look at the last frame to see where it stopped, fix the cause, and run again before reporting the work as done.
