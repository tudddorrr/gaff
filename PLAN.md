# gaff v1

A person writes a markdown document on their own machine. A teammate joins and edits it live. An agent fills it with context pulled from Jira, Trello, or Slack, keeping the sources on the device.

This is the work document for v1. When a step lands, delete it here: the code becomes the record. [AGENTS.md](AGENTS.md) holds what stays true.

## Where it stands

The tree boots a server and a placeholder window. Schema, migrations, discovery, revision grouping, and the container image exist. One port carries the HTTP API and a live Yjs log; [docs/sync.md](docs/sync.md) holds how.

## 2. Local app

- API: folders, documents, create, rename, move, delete.
- Sidebar tree, document list, empty state.
- Split pane: one plain text pane bound to the `Y.Text`, `MarkdownViewer` on the right, resizable.
- Autosave through `document_update`; the client writes and reads through the API only.
- An `editor` flow suite in `crates/gaff/tests/editor.rs` records the loop: type, see the preview, reopen, text intact.
- Delete a document with its updates, comments, and agent rows.

Done when: create a folder, write a document, quit, reopen, text is intact.

## 3. Local agents

- Chat panel per document, `Y.Array('chat')`, shared by everyone in the room.
- One agent per user: name, instructions, model, base URL, key. Attributed messages.
- Tools: `read_document`, `insert_markdown`, `replace_region`, `delete_region`, `fetch_source`, `list_used_context`.
- Agent regions carry `<!-- agent owner:u_1 id:r_88 -->`; refresh replaces a region, a human edit inside it is lost, and the UI tints it.
- One run per document at a time, claimed through `Y.Map('locks')` with an expiry.
- Every agent action is one transaction tagged `{ actor, actorKind: 'agent', runId }`, so it lands atomically and reverts as a group.
- Refuse to write where another client has a caret.
- Jira connector: email plus API token, ADF to markdown, `external_resource` cache, `agent_edit_source` and `agent_edit_ref` rows.

Done when: paste a Jira ticket into the chat, get a document, ask for citations, see them.

## 4. Accounts and publish

Split the server by where it runs. Steps 1 to 3 build in the flat tree; do the move here, before accounts arrive, so it stays one change instead of a rewrite. One package, two entrypoints:

```
server/src/
  db/        ORM wiring, naming, ids, and all ten entities in one place
  core/      used by both roles: sync rooms, ACL checks, revisions
  local/     runs on the user's machine: docs, agents, sources, publish
  remote/    runs on a server others reach: auth, tenancy, replication
  local.ts   entrypoint shipped inside the desktop app
  remote.ts  entrypoint shipped in the container
```

`local` and `remote` say where the code runs, which is the test for placing anything new. `Folder` is queried only by the local role, because the remote role never sees a folder tree, since sharing is per document.

`local/` never imports `remote/` and the reverse holds too. That boundary is what lets the remote bundle exclude the AI SDK and every connector, so the container exposed to the internet holds no model keys and no provider tokens.

Entities all live in `db/` rather than inside a role, because the shared ORM wiring would otherwise have to import from `local/` and `remote/`, which inverts the dependency. The boundary is enforced by what each entrypoint registers: `remote.ts` leaves out `Folder`, `AgentProfile`, `ExternalResource`, and the two edit-source tables, so a stray query against them fails instead of silently working. One schema for both for now: the remote database still carries those tables, empty.

- Local user becomes a member on first sign-in; existing documents keep their ids.
- Sign in with GitHub and Google. Self-hosted instances use usernames, passwords, and one-time invite links, with no email.
- Publish a document: the local server connects to a remote one as a Yjs client and replicates; attachments upload over HTTP, behind the 1 GB placeholder cap.
- Share by link, invite by link, roles owner, editor, commenter.
- Remote delete on next connect when a member is removed, best effort, and the UI says so.

Done when: two devices signed in as different people open the same document.

## 5. Multiplayer and history

- Presence and cursors over awareness.
- Comments in SQLite, anchored to relative positions, with resolve.
- History panel: revisions from `document_update`, block and word diff computed on the client with `similar`.
- Audit events for document, member, source, and agent actions, uploaded only for shared documents.

Done when: two browsers edit and comment on one document, and the panel shows who changed what.

## 6. Packaging

- The local server: the app starts and stops it, so a first run needs no terminal and no configuration.
- Single binary carrying that server, with migrations embedded.
- Signed builds for macOS arm64, Linux x64, Windows x64.
- Remote image: OIDC, one database file per workspace.
- Snapshot and prune job, `external_resource` TTL, `activity` retention.

## Out of v1

- Web build. A browser cannot own a local database, so it loses local-first and agents.
- Apple sign-in, auto-update, table grid editor, block editor, drag anywhere.
- Pricing, tiers, quotas. The 1 GB cap is a placeholder constant.

## Still open

- Who writes the first document, and about what. It decides whether the editor or the agent is the product.
- Whether history is complete forever or bounded by snapshots.
