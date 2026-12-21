# Working on Gaff

Gaff is a local-first desktop app: markdown documents, live collaboration, and agents that pull context from work tools.

[PLAN.md](PLAN.md) holds what is left to build for v1. This file holds what stays true after v1.

Explain concepts as if the reader has not written Rust or Rune - use plain language and don't assume prior knowledge.

## Stack, settled

| Layer | Choice |
|---|---|
| Client | Rust, Rune (pinned to `ce9aca8`) |
| Server | TypeScript on Node 26, Fastify, Hocuspocus |
| Sync | Yjs rooms, `yrs` in Rust, one binary protocol |
| Data | SQLite through `node:sqlite`, MikroORM v7 with `NodeSqliteDialect` |
| Agents | Vercel AI SDK, tools, bounded loops |
| Licence | MIT OR Apache-2.0, DCO sign-off, no CLA |

Import ORM symbols from `@mikro-orm/sql`, the driver in use. Do not add Postgres, Redis, or a queue service: one process, one SQLite file, one volume.

If a decision here looks wrong, report it. Do not swap the stack quietly.

## Shape

```
Rune app
 └─ always starts or finds a local server
     ├─ SQLite in the data directory
     ├─ connectors and agents run here
     └─ if signed in: replicates shared documents to a server
```

The client never touches a database. It speaks to a server, local or remote, through one API.

The server plays two roles from one package. `local` runs on the user's machine: documents, connectors, agents. `remote` runs on a server: auth, ACL, storage, replication, quota. The remote role holds no connectors and no model keys. Until step 4 of the plan lands, both live in one flat tree.

## Invariants

- Documents live on the device until shared. No account, no telemetry, no network contact before that.
- Agent context stays on the device. It never syncs, never enters the document, and never indexes for other members.
- Where a block came from stays internal: `agent_edit_source` plus `agent_edit_ref` link an edit to its sources. Citations appear only when the user asks.
- The user brings their own AI key. Gaff never spends tokens on anyone's behalf.
- History is derived from `document_update`, never stored twice. `src/history/revisions.ts` owns the grouping rule.
- Growth is capped by data, not by hope: `document_update` is pruned behind a snapshot at about 1 MB, `external_resource` expires after 30 days, `activity` keeps 90 days.
- Removing a member deletes their copy the next time that device connects. That is best effort, and the UI says so.
- Ports are discovered, not configured. The server binds what the OS gives it and publishes `server.url`.

## Conventions

- Node runs TypeScript directly. `tsconfig` sets `erasableSyntaxOnly`, so no decorators, enums, or parameter properties. Entities use `defineEntity` for that reason.
- `pnpm` only. No npm or yarn lockfiles.
- `oxlint` runs type-aware with type checking: `no-explicit-any`, `no-floating-promises`, `consistent-type-definitions` (`type`, never `interface`), `no-unused-vars`, and `no-restricted-imports` for `@mikro-orm/core`. Tests are exempt from `no-floating-promises` only.
- `oxfmt` owns formatting: no semicolons, single quotes, imports sorted with types first. Run `fmt:fix` and `lint:fix` before reporting.
- Ids are branded types on both sides: `Id<'Document'>` in TypeScript, `Id<Document>` in Rust. Never pass a raw string where an id belongs.
- One file per entity. Migrations come from `db:create --name <slug>`, are append-only, and are never edited after landing. The committed `.snapshot-*.json` is the diff base.
- Table names come from the naming strategy, so `ExternalResource` is `external_resource`. Set `tableName` only when a shipped migration fixed the name.
- Layers talk only to their neighbour. A route never reaches into a driver, a driver never renders.
- One file per route under `server/src/http/routes/`, one per resource under `crates/gaff/src/http/`.
- Every `.rs` file under `crates/gaff/src` and `crates/gaff/tests/flows` fits in 800 lines. `scripts/file-size.sh` checks the cap, and `sh scripts/check.sh` runs it. `scripts/file-size-exceptions.txt` only shrinks and holds no entry today. Split an oversized module instead of adding an exception.
- Colour comes from Rune: `rune::tok::theme()` for the pane and `rune_kit::Kit::neutral` for the components. A view names a token, never a hex: `k.c.text_base`, `k.c.page`, `k.c.pressed`.
- Name a colour by its role, never by the widget or hue that first needed it. `PANEL` and `BG` is how one window ends up with two palettes.
- `crate::theme` holds the sizes the code names as `const`s, and no colour at all. Rune owns the palette, so a colour never lands there.
- Every length is a multiple of 4, except `space::XXS` at 2, and strokes: a 1 px hairline and a 2 px marker. Type keeps its own scale, xs 12 to 4xl 36, so a type size sits off that grid.
- A row's left edge is its depth times the kit's indent, which `theme::INDENT` names. `every_level_steps_in_once` fails when a level drifts.
- A test for where a row lands, or for what the pointer is over, walks every case in one run and names each failing one: each kind of row against each place it can land, and the cases that must do nothing. A test per report leaves the other cases broken. The cases come from `docs/app.md`, not from the code. A test that measures where a thing stands finds that thing by name and fails when it is absent. A filtered list must never stand in for it.
- Every sentence the app shows comes from `crate::text::text(Message::…)`. A view imports the module as `words`, because Rune's `text()` draws an element. The brand and developer text are not sentences.
- A refusal is a code, never a sentence. The server sends `{ error: { code, params } }` and the client words it.
- `ui::guardrails::ui_names_no_raw_value` fails on a raw value outside `theme.rs` and on a literal outside `text.rs`. Fix the call site, not the test.
- Comments only for a gotcha, a required order, or a fact that lives in another file. In Rust, `///` sits on a type, a function or a method, and `//` sits on a constant, a field and a note inside a body. In TypeScript, `//` only: `///` there is a directive.
- A part that plays a role twice takes one size and one edge. `the_settings_rail_keeps_the_window_s_one_size_and_one_line` fails when a title, a row or a field drifts from its twin.
- User-facing text states what is true. Developer instructions appear only in debug builds.
- Commit subject only, lowercase, imperative, 72 characters maximum.

## Widgets

- A shared widget earns its place when it removes a decision from the call site, not when it shortens a name.
- Every control and mark comes from Rune: the kit's own `Button`, fields, menus, dialogs and toasts, and `icons.rs` for every mark. A view draws none of its own.
- Only a `Screen` method speaks to `http`.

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

sh scripts/dev.sh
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

Worktrees: Orca runs `scripts/setup.sh` from `orca.yaml`. It installs node deps, fetches crates, and writes `server/.env` with a data directory of the worktree's own. A worktree also gets `GAFF_DB` pointing at the primary checkout's `data/app.db`, so every checkout opens one database: an agent, a connector or a document made in one reaches all of them, and nothing is copied back. The first share leaves a timestamped copy of that file beside it, and a worktree that kept a database of its own before says where the file sits. Two servers may hold the file at once, and SQLite makes the second writer wait up to five seconds. A branch that rewrites a table changes the schema under every other checkout, so merge it before opening them. Each worktree builds into its own `target`, so a check never waits on another worktree's build. When `mbx` is installed, setup runs `mbx setup --yes` so plain Cargo shares compiled crates across every checkout from a cache in the user's cache directory, and the cache prunes itself. A checkout without `mbx` builds with plain Cargo. CI restores the same cache through `jdx/mr-boxington-action@v1`, saving on pushes to `main` and restoring on pull requests. Dev and test compile the dependencies twice and cannot share them, because the test profile carries no debug info.

## Verify before reporting

```
sh scripts/check.sh
```

Then boot the server on a temp `GAFF_DATA_DIR` and confirm `server.url` and `/health`.

After `/review` and its fixes, when the change alters what a user sees or does, run the `demo` skill and report the video path for a flow or the scene PNG path for a serverless state. Say so in one line when there is nothing to watch.

## Where things live

```
DESIGN.md                      the visual identity, as tokens and the rules that hold them
crates/gaff/src/theme.rs       tokens, gaff_theme(), use_palette()
crates/gaff/src/icons.rs       every mark the window draws, from Tabler
crates/gaff/src/text.rs        the words the client shows
crates/gaff/src/screen/       Screen state and the requests that change it
crates/gaff/src/headless.rs    headless window driver for flows
crates/gaff/src/scenes/        serverless Screen states for scene snapshots
crates/gaff/src/tree.rs        Row, Child, Drop, and the tree algebra
crates/gaff/src/drag.rs        press, carry, settle, release
crates/gaff/src/ui/            app root, sidebar, editor, chat, settings, search, blocks, markdown, offline
crates/gaff/tests/flows/       flow suites: one file per product area, end-to-end
.agents/skills/demo/           flow recorder, scene shots, and gallery
server/src/env.ts              ports, host, data dir
server/src/address.ts          publishes and checks server.url
server/src/db/                 ORM config, entities, naming strategy, migrations runner
server/src/history/            revision grouping
server/src/connectors/         one module per service: links, requests, markdown, cache
server/src/http/               Fastify
server/src/http/refusals.ts    codes and the server's English, for logs
server/src/sync/               Hocuspocus
server/migrations/             generated, append-only
server/test/                   node:test, logic only
docker/                        Dockerfile, example compose, Caddyfile
scripts/                       setup and dev orchestration
```
