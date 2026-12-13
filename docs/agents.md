# Agents

A device holds as many agents as a person makes, and one run per document answers with the first. A person asks in the room's chat, and the run writes the document through tools, in the same room every client reads.

## How it works

- An agent is a name, instructions, a subscription, a model, the effort it reasons at, and a key. `GET /agents` lists them with the subscriptions the server sends, `POST /agents` makes one, `PATCH` and `DELETE /agents/:id` change and remove it, and `GET /agents/:id/key` returns one key for the device's own form. No other answer carries a key, only whether one is stored.
- A run uses the first agent in the list, in the order the agents were made. It needs that one's model and key; without them the ask is refused with `agent_not_set_up`, so the person learns the reason before a request leaves the machine.
- One subscription ships today: OpenCode Go, whose gateway is fixed at `https://opencode.ai/inference/go/openai/v1`. The base URL is the server's, never a field, so nobody types an address and no answer carries one. `GAFF_MODEL_API` points a test at its own stub.
- The model a form offers is the subscription's entry in the models.dev catalog, limited to the chat models that call tools and shown by name. `GET /agent-models` reads it the first time a form opens, keeps the last copy in `models.json` in the data directory, and reads it again when that copy is a day old. A device with no network answers with the last copy, so a form still opens.
- The efforts a model offers come from its own catalog entry. The entry lists the levels and not the one the model takes by default. So an agent with no level sends none, and the model reasons at its own default. A level its model no longer lists is dropped the next time the form saves the agent.
- The model is reached through the Vercel AI SDK and `createOpenAICompatible`, which appends `/chat/completions` to the gateway. The effort reaches it as `reasoning_effort`.
- A run adds `x-opencode-session` to a request only when its agent is under OpenCode Go. The value is `ses_` and the document's id, so one conversation keeps one session for the gateway to route and cache. Which header goes out follows the provider id on the agent row, not the URL, so a second subscription on the same host gets none. A check sends the same header with the agent's id, because the gateway turns away a request without it.
- `POST /agent-check` asks the gateway whether a model and a key answer before anything is saved, so a wrong model or key is caught in the form rather than on the first ask. It sends one turn of one token.
- A run that fails says what the model answered, so a wrong model or key is visible in the chat instead of in the log.
- A message goes to `POST /documents/:id/messages`. The server appends it to the room's chat as that person, refuses with `agent_busy` when a run holds the lock, and otherwise answers 202 and starts the run.
- A run opens a direct connection to the document, so every tool writes into the copy the clients read and the log receives it. Its context carries the owner, kind `agent`, and its run id.
- The run takes `Y.Map('locks')` with an expiry of five minutes, and clears its own claim at the end. A run that dies leaves its claim until that expiry.
- The tools are `read_document`, `insert_markdown`, `replace_region`, `delete_region`, `read_trello_card`, `list_trello_cards` and `list_used_context`. The last one names the sources behind the block the run wrote, and [connectors.md](connectors.md) holds the two Trello ones.
- A block an agent writes opens with `<!-- agent owner:<user> id:<region> -->` and closes with `<!-- /agent -->`. The id comes back from `insert_markdown`, so a later ask can replace that block in place.
- Each write is one Yjs transaction, so an edit lands whole or not at all.
- `agent_edit_source` holds one row per block, keyed by document and region id, with the block's first line as its summary. `agent_edit_ref` hangs a source off that row. It stays empty until a connector read comes before a write, which [connectors.md](connectors.md) covers.
- A run reads the last twenty chat lines as its prompt, and stops after twelve steps.
- The agent writes under the person who asked, and the chat colours the lines a run wrote.
- A run that fails says so in the chat, because the chat is the only surface a person watches.

## Rules

- One run per document at a time. A second ask is refused, never queued.
- A run only clears the claim it took, so a late finish never frees the run after it.
- The model never writes the marker itself. The tool owns the marker, so a block cannot be half marked.
- `replace_region` and `delete_region` name a region that is already in the document. An unknown id is answered to the model as a plain sentence, not as a crash.
- An agent's edit carries its run id, and the row it lands in names the actor of its first update, so history can tell a run from a person.
- A person's message goes in through its own connection as that person, so a chat line's author is never the agent.
- The refusal is a code, and the client words it. The server sends `agent_busy` and `agent_not_set_up`.

## Not now

- A caret rule. The agent writes wherever it must, and a member's caret can lose its place. Awareness would carry the caret, and the client sends none today.
- A tint on a block an agent wrote. The marker is a comment, invisible in the rendered text, and the preview has no hook per block.
- Streaming. A reply lands when the answer is whole, so the chat is quiet until then.
- A per-user or per-day budget. The step limit bounds one run, and nothing bounds the day.
- A key encrypted at rest. The agent table holds it in clear text, on the device.
- A claim that costs no log row. The claim rides the room, so it lands in `document_update` like any other update, and pruning bounds it with the rest.
