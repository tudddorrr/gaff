# Sync

One port, one log. A Rust replica edits a document over a websocket that shares the HTTP port, and the server keeps every edit in `document_update`.

## How it works

- The server builds one `node:http` server and gives it to Fastify through `serverFactory`. Fastify answers `/health` and the API. An `upgrade` event goes to crossws, which hands the socket to hocuspocus core. A self-hoster proxies one upstream.
- crossws mounts hocuspocus directly, because hocuspocus 4.9 keeps `handleUpgrade` private in a `Server` class that opens its own port. `server/src/sync/server.ts` repeats the open, message, and close glue.
- `server.url` holds one line, `http <url>`. The client reads the file before each attempt, so a server that restarts on another port is found again.
- The client sends an auth frame that carries `actor` and `kind`. The server writes `actor_id` and `actor_kind` on every row it stores, so history has a real author.
- The server refuses a connection when the token is bad, the room name is not a uuid, or no `Document` row has that id. hocuspocus sends the reason to the client and logs it.
- Opening a room replays that document's rows in `seq` order into a fresh `Y.Doc`. The log is the only store.
- The server owns `seq` and assigns it per document through a promise chain, so two flushes cannot pick the same number. `document_update_document_id_seq_unique` stops a second process.
- Edits buffer for one second and merge into one row. A burst of typing becomes one row, not one row per keystroke.
- A row names the actor of its first update in the window. Two people typing inside the same second share one row and one name.
- The Rust client retries every 500 ms, re-reads `server.url`, and re-syncs with a step 1 handshake. An edit made while the link is down reaches the server on the next connect. A refusal, such as a bad token or a missing document, ends the loop and is returned to the caller.
- The socket answers on `/sync`. hocuspocus names the room in each frame, not in the URL.
- The client sends a step-1 frame every 20 s. The server drops a client that says nothing for 60 s, so without it an idle room unloads and the next connect replays the whole log.
- The room holds `Y.Array('chat')`, one JSON string per line: the writer, whether an agent wrote it, and the text. A line never changes, so two writers never edit one.
- A server-side writer opens a direct connection to the same room, so an agent's edit reaches every client and lands in the log like a person's.
- The context a connection carries names the actor, its kind and its run, so an agent's row holds `actor_kind` `agent` and its `run_id`.
- `Y.Map('locks')` holds one claim per room. A run takes it with an expiry, and a second ask is refused while the claim stands.

## Rules

- A row is written once and never edited. A new flush appends.
- A room needs a `Document` row. Only the document API creates one.
- A hard kill loses at most the second that is still buffered.
- The client never touches the database. It speaks to the server only.
- A run writes as `agent` and a message a person typed goes in as that person, so a row's kind is the actor of its first update.
- A claim outlives a crash only until its expiry, five minutes. Only the run that took it can clear it.

## Not now

- Snapshots and pruning. Opening a room costs one pass over its whole log until step 6 bounds it.
- A person's activity. Awareness carries each window's caret block and a run's current step. What a person is doing beyond the block their caret stands in is not carried.
- A visible editor. Step 2 binds `Y.Text` to the window.
- A lock outside the room. Two machines reach the same document through its own `locks` map.
- Server or agent writes. Only an authenticated connection can change a document, so every row has an actor. Step 3 adds the agent, and it joins the same way.
- Two ports. Cut: one upstream for a self-hoster, and one URL to publish.
- A signed token. Cut: the client states its own actor until step 4 replaces the token with a session.
