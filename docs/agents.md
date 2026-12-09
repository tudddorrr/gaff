# Agents

One agent per person, one run per document. A person asks in the room's chat, and the run writes the document through tools, in the same room every client reads.

## How it works

- A device holds one profile: a display name, instructions, a model, a base URL and a key. `GET` and `PATCH /agent-profile` read and write it, and the key itself never comes back in an answer, only whether one is stored.
- A run needs all three of model, base URL and key. Without them the ask is refused with `agent_not_set_up`, so the person learns the reason before a request leaves the machine.
- The profile reaches a model through the Vercel AI SDK and `createOpenAICompatible`, so any endpoint that speaks the OpenAI shape works, which is what a person's own key usually reaches. The field takes a base URL and the SDK appends `/chat/completions`, so a whole endpoint pasted into it keeps only its base.
- A request to the opencode console gateway, and only that gateway, carries `x-opencode-session`: a stable session named by the document, which the gateway needs to route the conversation and reuse its cache.
- A run that fails says what the model answered, so a wrong base URL, model or key is visible in the chat instead of in the log.
- A message goes to `POST /documents/:id/messages`. The server appends it to the room's chat as that person, refuses with `agent_busy` when a run holds the lock, and otherwise answers 202 and starts the run.
- A run opens a direct connection to the document, so every tool writes into the copy the clients read and the log receives it. Its context carries the owner, kind `agent`, and its run id.
- The run takes `Y.Map('locks')` with an expiry of five minutes, and clears its own claim at the end. A run that dies leaves its claim until that expiry.
- The tools are `read_document`, `insert_markdown`, `replace_region`, `delete_region` and `list_used_context`. The last one names the sources behind the block the run wrote.
- A block an agent writes opens with `<!-- agent owner:<user> id:<region> -->` and closes with `<!-- /agent -->`. The id comes back from `insert_markdown`, so a later ask can replace that block in place.
- Each write is one Yjs transaction, so an edit lands whole or not at all.
- `agent_edit_source` holds one row per block, keyed by document and region id, with the block's first line as its summary. `agent_edit_ref` hangs a source off that row, and stays empty until a connector fills it.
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

- The Jira connector. Email and token, a pasted ticket, the body walked to markdown, the cache in `external_resource`. Nothing fetches yet, so `agent_edit_ref` stays empty and a citation has no source to name.
- A caret rule. The agent writes wherever it must, and a member's caret can lose its place. Awareness would carry the caret, and the client sends none today.
- A tint on a block an agent wrote. The marker is a comment, invisible in the rendered text, and the preview has no hook per block.
- Streaming. A reply lands when the answer is whole, so the chat is quiet until then.
- A per-user or per-day budget. The step limit bounds one run, and nothing bounds the day.
- A key encrypted at rest. The profile table holds it in clear text, on the device.
- A claim that costs no log row. The claim rides the room, so it lands in `document_update` like any other update, and pruning bounds it with the rest.
