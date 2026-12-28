# Working on Gaff

Gaff is a local-first desktop app: markdown documents, live collaboration, and agents that pull context from work tools.

[PLAN.md](PLAN.md) holds what is left to build for v1. This file holds what stays true after v1.

Explain concepts as if the reader has not written Rust or Rune - use plain language and don't assume prior knowledge.
An overview of a change says what a person using the app now sees or does, and names no file path, symbol or error code unless the reader asks.

## Stack, settled

One process, one SQLite file, one volume. Do not add Postgres, Redis, or a queue service. If a decision looks wrong, report it. Do not swap the stack quietly.

## Shape

The client does not touch a database. It calls a server, local or remote, through one API.

The server plays two roles from one package. `local` runs on the user's machine: documents, connectors, agents. `remote` runs on a server: auth, ACL, storage, replication, quota. The remote role holds no connectors and no model keys.

## Invariants

- Documents live on the device until shared. No account, no telemetry, no network contact before that.
- Agent context stays on the device. It does not sync, enter the document, or index for other members.
- Where a block came from stays internal: `agent_edit_source` plus `agent_edit_ref` link an edit to its sources. Citations appear only when the user asks.
- The user brings their own AI key. Gaff does not spend tokens on anyone's behalf.
- History is derived from `document_update` and not stored twice. [PLAN.md](PLAN.md) step 4 holds the history panel.
- Removing a member deletes their copy the next time that device connects. That is best effort, and the UI says so.
- Ports are discovered, not configured. The server binds what the OS gives it and publishes `server.url`.

## Conventions

- Ids are branded types on both sides: `Id<'Document'>` in TypeScript, `Id<Document>` in Rust. A raw string does not belong where an id goes, so an id from one table cannot land in another.
- One file per entity. Migrations are append-only, because a shipped migration is history. The committed `.snapshot-*.json` is the diff base.
- Set `tableName` only when a shipped migration fixed the name.
- A layer calls only its neighbour. A route does not reach into a driver, and a driver does not render.
- One file per route under `server/src/http/routes/`, one per resource under `crates/gaff/src/http/`.
- Every `.rs` file under `crates/gaff/src` and `crates/gaff/tests/flows` fits in 800 lines. Split an oversized module instead of adding an exception.
- Name a colour by its role, not by the widget or hue that first needed it. `PANEL` and `BG` is how one window ends up with two palettes.
- `crate::theme` holds the sizes the code names as `const`s, and no colour at all. Rune owns the palette, so a colour does not land there.
- Every length is a multiple of 4, except `space::XXS` at 2, and strokes: a 1 px hairline and a 2 px marker. Type keeps its own scale, xs 12 to 4xl 36, so a type size sits off that grid.
- A row's left edge is its depth times the kit's indent, which `theme::INDENT` names.
- A test for a behaviour with several cases, such as where a row lands, what the pointer is over or what undo puts back, walks every case from `docs/app.md` and names each failure.
- Every sentence the app shows comes from `crate::text::text(Message::…)`. A view imports the module as `words`, because Rune's `text()` draws an element. The brand and developer text are not sentences.
- A refusal is a code, not a sentence. The server sends `{ error: { code, params } }` and the client words it.
- When a guardrails test fails, fix the call site, not the test.
- Comments only for a gotcha, a required order, or a fact that lives in another file. In Rust, `///` sits on a type, a function or a method, and `//` sits on a constant, a field and a note inside a body. In TypeScript, `//` only: `///` there is a directive.
- A part used in two roles takes one size and one edge.
- A new part takes its air, corner and type size from the part it sits beside or matches. When the user names that part as the reference, read its value from the code and leave the named part alone.
- When the user steers a colour, size or gap without naming its value, show two or three values in the design frame and ask which one before changing the code.
- User-facing text states what is true. Developer instructions appear only in debug builds.
- Commit subject only, lowercase, imperative, 72 characters maximum.

## Design

- A Doop page holds one set of frames: update the frames it already has instead of adding new ones, and delete the option frames once the user picks.

## Widgets

- A shared widget removes a decision from the call site. Shortening a name is not enough.
- Every control and mark comes from Rune: the kit's own `Button`, fields, menus, dialogs and toasts, and `icons.rs` for every mark. A view does not draw its own.
- Copy an icon's path from the Tabler source. Never retype it from memory.
- Only a `Screen` method calls `http`.

## Commands

```
pnpm -C server install
sh scripts/dev.sh             # server plus client, one command
pnpm -C server dev            # server only, ports come from server.url
pnpm -C server test
pnpm -C server typecheck
pnpm -C server lint
pnpm -C server fmt
pnpm -C server build
pnpm -C server db:create --name <slug>
pnpm -C server db:up

sh .agents/skills/demo/demo.sh [suite] [flow]       # record flows, open the gallery
sh .agents/skills/demo/record.sh [suite] [flow]     # record flows, print video paths
sh .agents/skills/demo/shot.sh [suite] [flow]       # record flows, print PNG paths
sh .agents/skills/demo/shot.sh scene <name|all>     # render scenes, print PNG paths

cargo test -p gaff
cargo fmt --all
cargo clippy -p gaff --all-targets -- -D warnings
sh scripts/check.sh          # every check, one run
sh scripts/file-size.sh      # line cap on client sources and flow suites

docker build -f docker/Dockerfile -t gaff:dev .
docker compose -f docker/compose.example.yaml up
```

Worktrees share the primary checkout's `data/app.db` through `GAFF_DB`, so a document or agent made in one reaches all of them and nothing is copied back. The first share leaves a timestamped copy beside that file. Two servers may hold it at once, and SQLite makes the second writer wait up to five seconds. A branch that rewrites a table changes the schema under every other checkout, so merge it before opening them.

## Verify before reporting

```
sh scripts/check.sh
```

Then boot the server on a temp `GAFF_DATA_DIR` and confirm `server.url` and `/health`.

After `/review` and its fixes, when the change alters what a user sees or does, run the `demo` skill and report the video path for a flow or the scene PNG path for a serverless state. Say so in one line when there is nothing to watch.
