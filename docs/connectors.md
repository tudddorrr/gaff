# Connectors

A connector is one account on one outside service. The agent reads a card from it and writes the document from what it read. The text stays on the device.

## How it works

- A device holds any number of connectors. A row names the service, a name the person chose, and the values that service's fields hold. Trello takes its API key and a token. The key comes from Trello Auth inside the app's Power-Up, beside a Secret that signs OAuth. A token is generated from the key and that secret, by the Token link on the same page or by authorizing the key, and it is the token the API calls take, so the Secret never goes in the token box.
- A service's steps are its dialog. A step has a heading the dialog numbers, an optional sentence, an optional link to the page that hands its value out, and the box it fills. A link may name a box as `{field}`: the dialog fills it from the boxes as they stand, and with that box still empty it says which one to fill and opens nothing.
- Trello's steps are: create a Power-Up, at `https://trello.com/apps/admin/new`; its API key; allow Trello to read, which opens the authorize page with the key filled in; and the token that page shows.
- A check that fails names the box the service turned down, from the service's own words, and the line stands under that box rather than at the dialog's foot.
- A service is one entry in `server/src/connectors/sources.ts`: its id, its label, and the fields it asks for, each with a name, a label and whether it is a secret. The page draws a group and a dialog per service the server names, so a second service adds no page code.
- `GET /connectors` answers the rows and the services together, with every value, for the device's own page. The remote role must never register it. `POST /connectors` appends one and answers 201. `PATCH /connectors/:id` writes the name and the values, dropping a box the service does not ask for. `DELETE /connectors/:id` removes the row. `POST /connectors/:id/check` sends the boxes a dialog holds, before they are saved.
- A new row lands with no name and empty values, so its dialog stands at once. The name is required, and Save answers *This field is required.* under it until one stands.
- A name a row already holds takes the next free number, the same way two folders of one level do.
- The Connectors page groups the rows by service, with the service's name over them. A row holds the service's mark in a tile, the name, and the pencil and trash that act on it. Add connector stands at the page's trailing edge, and opens a menu of the services the server names, each with its mark. The menu hangs under the button, closes on a choice, on Escape, or on a press outside it, and a choice adds a row and opens its dialog. With no row at all, the page is one centred sentence under the same button.
- A row's pencil, and Add connector, open one dialog: the name, then the service's own boxes. A secret opens under dots with an eye beside it, and Save puts it back under dots. Check asks the service whether the boxes answer and says what it answered under them, in green or in the danger colour, before anything is saved. The line reports the last check, so it goes as soon as a box changes under it. Cancel closes the dialog, and a row added and never named goes with it.
- A removed connector asks first, then goes. The rows in `external_resource` name no connector, so the cards it read stay on the device.
- The agent has two tools. `read_trello_card` takes a card link. `list_trello_cards` takes a board link and one list name to narrow it.
- A card link reads `https://trello.com/c/<shortLink>`, and a board link `https://trello.com/b/<id>`. A card belongs to one account, so a read asks each connector in the order they were added and stops at the first that answers. A refusal or a miss moves on to the next.
- A card becomes markdown: the name as a heading, then the list, the labels, the members, the due date and the card's link, then the description as it stands, then each checklist, then the newest five comments.
- A board becomes markdown grouped by list, open cards only, cut at a hundred, each card with its name and its link.
- A read writes `external_resource`, keyed by owner, source and card id. A row read within the hour answers the next read with no request, and an older row is fetched again and replaced. The board list is never cached, because cards move.
- A write that follows a read puts the card under the block's `agent_edit_source` row, as an `agent_edit_ref`. `list_used_context` names that card's link, so a person who asks where a block came from is answered.
- A card is outside text, so the markdown it becomes breaks any block marker in it: `<!--` comes back as `<!--` followed by a zero-width space. Without that, a card could close the block it lands in, or name a block that is not there.
- A failure reaches the model as a sentence: no connector on the device, a link that names no card, a key Trello refuses, or a board that did not answer. The run carries on, and the chat repeats what went wrong.

## Rules

- One module per service, under `server/src/connectors/`. `trello.ts` owns the links, the requests, the markdown and the cache.
- `sources.ts` names the services a connector can reach, and the column holds one of them. A device refuses a row that names a service it does not know, because no read can use it. A new service lands there, as one variant of `Source` on the client, and as one module.
- The key and the token ride the query string, which is the shape Trello documents.
- Nothing here reaches a model. The connector answers the tool, and the tool answers the model.
- No connector's secret leaves the device. The remote role holds no connector and no key.
- The host is `https://api.trello.com`, one constant in `trello.ts`, because it never changes. A test points a device at a stub by rewriting that host at `fetch` before the app loads, so no request leaves the machine.
- The markdown lives in `external_resource.body` and the answer Trello gave in `raw`. No job removes a row yet, so the table grows with every card read. `PLAN.md` holds the 30-day expiry as work still to come.

## Not now

- Attachments and images. A card's files are links, and the document takes text.
- A menu of services when Add connector is pressed. With one service there is nothing to choose, so the button opens that service's dialog; the menu arrives with the second one.
- Picking a connector by name. Trying each in turn is one rule and no extra words in the chat.
- Writing to a card. The connector reads, and the document is where a person writes.
- A search across a board, or a card picker. A person pastes the card they mean.
- A cache keyed by connector. A short link is unique across accounts, so the card id is the key.
- A Jira connector. Jira wants a body format walked to markdown and an account email, so it is its own module beside this one.
