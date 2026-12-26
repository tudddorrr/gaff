---
name: demo
description: Record a user flow as video, or a serverless screen state as a PNG, headlessly. Use when a change alters what a user sees or does, and only once the change has stopped moving.
---

# Demo

A video of the flow beats a description of it. This skill has two modes: flows run one flow test against the real server, keep every screen the app shows, stitch them into a video, and open the gallery; scenes apply one serverless `Screen` state and render it to a PNG through the app's Rune CLI.

## Run it once, when the work has stopped moving

Run the recording after `/review` has come back and you have applied what you accept. Not before: a recording made while a screen still moves is thrown away by the next edit.

To look at a flow while working, run `sh .agents/skills/demo/shot.sh <suite>` and read the PNGs it prints. To look at a serverless state, run `sh .agents/skills/demo/shot.sh scene <name>` and read the PNG it prints. The gallery is for the end of the work, not for looking.

## Compare what plays one role

A frame shows what no check does. Compare the parts that play one role: a title with a title, a row in one panel with a row in the next, a field with the field under it, a button with the button beside it, the two views of one pane. A size, an edge or a gap that differs is a defect the user reports back. Measure the frame, fix it, take the frame again.

A change that animates shows frames between its two states. Read those frames, not only the settled one, or a missing or wrong transition passes unseen.

Look at the frame for every state a change adds or touches: pending, empty, a window edge with no room, and long words.

After a follow-up, judge it yourself. Record again when the follow-up changes what a user sees or does. Skip it for a rename, a comment, a lint fix, or anything a reader could not notice.

Do not run it at all when the change has nothing to watch. Say so in one line.

## Scenes are one state

Scenes live in `crates/gaff/src/scenes/`. Each entry names a serverless `Screen` state and renders without a server. Use a scene when the screen can be built from `Screen` state and no HTTP exchange is needed. Use a flow when the change needs the real server, assertions, or video.

```
sh .agents/skills/demo/shot.sh scene workspace       # one scene, prints the PNG path
sh .agents/skills/demo/shot.sh scene all             # every scene in the table
cargo run -q -p gaff -- --list-scenes                # names from the table
cargo run -q -p gaff -- --scene offline --snap out.png --tree tree.json --size 1280x720
cargo run -q -p gaff -- --scene workspace --script script.json
```

`shot.sh scene` renders at 1280x720 and writes PNGs to `target/demo/scenes`, or to `GAFF_DEMO_OUT`. The Rune CLI also accepts `--tree`, `--script`, `--at` and `--settle` for deeper checks. Scenes do not record video. Every scene's expected words and keys live in `crates/gaff/src/scenes/tests.rs`, whose test walks the whole table in one run. Scenes do not appear in the gallery. The gallery holds flow videos only.

## The flow is the test

Flows run against the real server and prove an outcome a person can see. Flows live in suites under `crates/gaff/tests/flows/`: one file per product area, holding one or more flows. Name the file after what a user does, not after the subsystem: `connect_to_server.rs`, `type_in_a_document.rs`, `edit_together.rs`, `ask_the_agent.rs`. The suite files share one test binary, `main.rs`, so a check links the client once. Shared helpers sit in `tests/flows/support/mod.rs`.

```
sh .agents/skills/demo/record.sh type_in_a_document                            # videos, no gallery
sh .agents/skills/demo/record.sh type_in_a_document reopen_keeps_the_text     # one flow of one suite
sh .agents/skills/demo/shot.sh type_in_a_document                              # PNGs to read, no video
sh .agents/skills/demo/demo.sh type_in_a_document                              # videos, then the gallery
sh .agents/skills/demo/demo.sh                                                 # every suite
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
