# Agents

A device holds as many agents as a person makes, and one run per document answers with the first. A person asks in the room's chat, and the run writes the document through tools, in the same room every client reads.

## How it works

- An agent is a name, instructions, a subscription, a model, the effort it reasons at, and a key. `GET /agents` lists them with the subscriptions the server sends, `POST /agents` makes one, `PATCH` and `DELETE /agents/:id` change and remove it, and `GET /agents/:id/key` returns one key for the device's own form. No other answer carries a key, only whether one is stored.
- A run uses the first agent in the list, in the order the agents were made. It needs that one's model and key; without them the ask is refused with `agent_not_set_up`, so the person learns the reason before a request leaves the machine.
- One subscription ships today: OpenCode Go, whose gateway is fixed at `https://opencode.ai/inference/go/openai/v1`. The base URL is the server's, never a field, so nobody types an address and no answer carries one. `GAFF_MODEL_API` points a test at its own stub.
- The model a form offers is the subscription's entry in the models.dev catalog, limited to the chat models that call tools and shown by name. `GET /agent-models` reads it the first time a form opens, keeps the last copy in `models.json` in the data directory, and reads it again when that copy is a day old. A device with no network answers with the last copy, so a form still opens.
- The efforts a model offers come from its own catalog entry. The entry lists the levels and not the one the model takes by default. So an agent with no level sends none, and the model reasons at its own default. A level its model no longer lists is dropped the next time the form saves the agent.
- The effort reaches the gateway as `reasoning_effort`.
- A run adds `x-opencode-session` to a request only when its agent is under OpenCode Go. The value is `ses_` and the document's id, so one conversation keeps one session for the gateway to route and cache. Which header goes out follows the provider id on the agent row, not the URL, so a second subscription on the same host gets none. A check sends the same header with the agent's id, because the gateway turns away a request without it.
- `POST /agent-check` asks the gateway whether a model and a key answer before anything is saved, so a wrong model or key is caught in the form rather than on the first ask. It sends one turn of one token.
- A run that fails says what the model answered, so a wrong model or key is visible in the chat instead of in the log.
- A message goes to `POST /documents/:id/messages`. The server appends it to the room's chat as that person, refuses with `agent_busy` when a run holds the lock, and otherwise answers 202 and starts the run.
- A run opens a direct connection to the document, so every tool writes into the copy the clients read and the log receives it. Its context carries the owner, kind `agent`, and its run id.
- The run takes `Y.Map('locks')` with an expiry of five minutes, and clears its own claim at the end. A run that dies leaves its claim until that expiry.
- A run reports its current step in its awareness state: `thinking` before each model call, then the tool's own name as a tool starts. A write step also reports its place: the first line of what it writes, else the heading it writes under, else the end of the document. It also carries the short status line the agent set with `set_status`, which the bar shows in place of the step words. The status asks for a new complete phrase before each tool call or distinct activity, under 30 characters, present tense, high level, that reads on its own, with no links, secrets or detail from sources, and never for being done; the server trims whitespace, drops trailing dots, and rejects a line that is empty, over 30 characters, or only says done. When no status stands, the client words the step code from `text.rs`, and a code it does not know reads as thinking. The run clears its awareness at the end, so a window that opens mid-run reads the step from the room and no progress line enters the log. Each report yields one turn of the server's event loop, so the awareness flush carries the step before the next one overwrites it.
- The document tools are `read_document`, `edit_document`, `lock_blocks`, `unlock_blocks`, `list_used_context` and `set_status`. `read_document` prefixes every block with a short handle taken from its stored block id. `edit_document` takes a batch of insert, replace, delete, and exact text edits, checks every handle before changing anything, and returns the new region id and handles. `list_used_context` names the sources behind the block the run wrote, `set_status` sets the short line the bar shows, and [connectors.md](connectors.md) holds the connector tools the run gets from its connected servers.
- A block an agent writes keeps its region and owner on the block in the room, not in the words. An edit or replace gives the touched block a fresh region and owner for this run. `edit_document` batches ops and returns the new handles and region id.
- A write streams into the room. One transaction places the blocks with their first piece in them, then later transactions append the rest of each block's text in pieces of about 24 characters on a 30 ms pause, breaking only after a word. Every window watches the words arrive. A run that dies mid-write can leave part of a block in the document, and the next ask can replace that region.
- `agent_edit_source` holds one row per block, keyed by document and region id, with the block's first line as its summary. `agent_edit_ref` hangs a source off that row. It stays empty until a connector read comes before a write, which [connectors.md](connectors.md) covers.
- A run reads the last twenty chat lines as its prompt, and stops after twenty-four steps. Every finished run appends one line to `usage.jsonl` in the data directory: the run and document ids, agent, provider, model, effort, outcome, steps, input, cached and output tokens, reasoning tokens, and duration in milliseconds. A run that ends with no words from the model, often at the step limit, asks the model once more with the same system prompt and instructions to report the outcome in its own words; the follow-up names what happened and carries no tools. The chat reply says what changed or why nothing changed, not a recap of the document.
- The agent writes under the person who asked, and the chat colours the lines a run wrote.
- A run that fails says so in the chat, because the chat is the only surface a person watches.

## Rules

- One run per document at a time. A second ask is refused, never queued.
- A run only clears the claim it took, so a late finish never frees the run after it.
- The model never writes the marker itself. The tool owns the marker, so a block cannot be half marked.
- A handle names one block at the time of the call. A missing, deleted, or ambiguous handle is answered as a plain sentence and rejects the whole edit batch. A lock claims blocks by id; its five-minute expiry slides forward on each document tool call from the same run, and the run releases all its claims when it ends. A person edit inside a claimed block is refused, and the window marks the locked block.
- An agent's edit carries its run id, and the row it lands in names the actor of its first update, so history can tell a run from a person.
- A person's message goes in through its own connection as that person, so a chat line's author is never the agent.
- Progress names no outside source. A step never names a card, so agent context stays on the device. A write step's place names words already standing in the shared document, or words the step is about to write there, and nothing else.
- The refusal is a code, and the client words it. The server sends `agent_busy` and `agent_not_set_up`.

## Not now

- A caret rule. The agent writes wherever it must, and a member's caret can lose its place. Awareness would carry the caret, and the client sends none today.
- A tint on a block an agent wrote. The block keeps its region and owner in the room and draws no fill of its own.
- A kept trail of steps. Steps live in awareness and clear when the run ends. Only the person's message, the agent's reply and a failure stay in the chat.
- A per-user or per-day budget. The step limit bounds one run, and nothing bounds the day.
- A key encrypted at rest. The agent table holds it in clear text, on the device.
- A claim that costs no log row. The claim rides the room, so it lands in `document_update` like any other update, and pruning bounds it with the rest.
