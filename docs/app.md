# The app

One window: a bar of open documents across the top, a folder tree on the left, the document in the middle, the chat card on the right. The tree comes from the HTTP API, the text from the room.

## How it works

- The window draws its own bar across the top, 44 tall. The platform's traffic lights sit at its leading edge, then two marks: the search and the chat. A tab for every document a person has open follows them, and the empty stretch drags the window. The gear ends the bar, past every tab, so it never moves as documents open.
- A tab names its document and takes the card's fill while the pane shows it. Its name stops at 160 px and the rest elides, so three open documents never squeeze the bar. The mark on the tab in force closes it, and the pane falls back to the tab beside it. A press on a tab shows that document.
- The search mark opens a palette over the window: a field at its head and, under it, the documents whose name holds the words, each with the folder that holds it. A folder that is closed still gives up what it hides. The arrows move, Enter or a press opens the document the row names, and Escape, a press outside, or the mark again puts the palette away. ⌘K on a Mac, Ctrl+K elsewhere, opens it wherever the keyboard was.
- Both bar marks take the tab's fill under the pointer, and the chat mark keeps it while the chat shows.
- The chat mark puts the chat away and brings it back. A window with no room open shows no chat at all.
- The foot of the tree holds how the room stands. Nothing else stands down there.
- A search narrows the tree: a row whose name holds the words stays, with the folders over it, and a folder opens to show a match inside it. An empty field leaves every row where it was.
- The device reads two kinds of secret back: `GET /agent-profile/key` answers the model's key, and `GET /connectors` answers each connector's. Both are for the page that masks, reveals and replaces them. Every other answer leaves them out, and the remote role must never register either route.
- The server mints one local `User` on first boot and publishes its id under the URL in `server.url`. The client reads that line, so every document it creates has an owner and every room has an actor.
- Folders and documents are flat lists over HTTP: `GET` and `POST /folders`, `PATCH` and `DELETE /folders/:id`, and the same four for `/documents`. The client nests folders itself.
- A document is a row plus a room. `POST /documents` creates the row a room needs. Text never passes through HTTP.
- A device that holds no documents comes up with one: `Welcome to Gaff`, a tour of the window, of where writing lives and of what an agent needs. Boot writes it into an empty document list as one room update, and a boot that finds a document leaves the list alone.
- The tree is a Rune sidebar: one row per folder and document, each with its mark first and its name after. A level inside steps in by the kit's indent, and a folder's mark opens with the folder, so the shape says what a press will do. The row under the pointer and the row in force take the kit's selected fill.
 The third leaves every row at its own level, and changes nothing on the server. The selected row names the level: under the selected folder, or beside the selected document, and at the root when nothing is selected.
- A right press opens the row's menu where the pointer is. The platform draws it: four actions on a folder, two on a document, each with the chord it answers. A folder's menu also makes a folder or a document inside it.
- The window answers those chords with no menu open: New folder, New document, Rename and Delete. The chord acts on the selected row, which is the row the menu would act on. Each row's press selects it.
- The row's menu opens its name for typing. The field opens on the whole name with all of it taken, so the first keystroke replaces it, and it takes the type of the name it replaces. Enter, or a press on any other row or control, sends the `PATCH`. Escape on a row that was never named removes it. The row keeps its old name to a screen reader until the request lands.
- A press on a folder row opens or closes it, and a press on a document row opens the document and gives it the keyboard.
- The pane is one editable surface. It holds the room's markdown and draws it with the marks that give it its shape: a heading steps up, emphasis gains weight or slant, code takes the mono face, and a link carries the accent. The text a person sees is the text the room holds.
- A change becomes a diff of the common prefix and the common suffix, so one keystroke appends one small update to the `Y.Text`. A remote update takes the room's text and leaves the caret where the person had it.
- The tree and the chat take a drag from their own edge, so a person sets how much room each holds. A drag stops at one floor for either panel, 240 px, so the tree and the chat are never held narrower than one another, and the pane keeps whatever is left.
- While the agent has no model, no address or no key, which are the three a run needs, the chat is one block and no field: the mark of an agent, No agent yet, what an agent reads and where the key lives, then Set up an agent, which opens the page that holds the three. A message is never typed into a room that cannot answer it.
- The chat is a card on the window rather than a third column: it keeps a small margin on every side but the one the drag finds, its own hairline, fill and small corner. It stands on the right, and only beside a document that has a name. A document holds `Untitled` until a person names it, so a new document takes its room and its chat together. The column lists the room's lines, each under its writer's name, and an agent's line carries the accent colour on that name. The room follows its newest line while a person is at its foot, so a line that arrives, from either side, lands in view; scrolling up lets go, so reading back is never pulled away.
- The gear at the bar's trailing edge puts a page in place of the workspace, so the tree and the chat stand down while it holds. ⌘, on a Mac, Ctrl+, elsewhere, opens it wherever the keyboard was, and its name carries the chord. The page draws the same bar as the window, holding the way back and Settings, whichever page stands. Its rail takes the tree's width and edge, and lists the pages as rows: a mark, then the name, and the page in force takes the row's selected fill. The page opens on Agents. The body is one column 480 wide, centred, with a label over each field. Escape, or the back mark, returns the window to where it stood, and the next open starts from Agents again.
- The Agents page holds the form: name, instructions, model, base URL, key. Each box carries its own label, and each but the key names what it wants while it holds nothing. The key box opens under dots when the device holds a key and plain when it holds none, so it can be typed in. An eye at its end hides or reads it. Save puts a held key back under dots.
- The Connectors page lists one group per service, the service's name over its rows. A row holds the service's mark in a tile, the connector's name, and a pencil and a trash at its trailing end. Add connector stands at the page's trailing edge. It opens a menu of the services a row can be added for, hung under the button and closed by a choice, Escape, or a press outside. A device with no connector at all gets the same menu over one centred block: No connectors yet., and what a connector does.
- The pencil, and Add connector, open a dialog over the page: the connector's name, then the service's steps, numbered, then Check, Cancel and Save. A step carries a heading, a sentence, a link to the page that hands the value out, and the box it fills, in that order. A link in the accent opens the page in the browser, with the boxes filled in where it names one; a link that needs a box still empty says which one to fill and opens nothing. A secret box opens under dots with a grey eye at its end, and Save puts it back under dots. Check asks the service before anything is saved. A refusal stands under the box the service named, in the danger colour, and *Connection successful* stands above the buttons; either line goes as soon as a box is edited. Cancel closes the dialog, and a row that was added and never named goes with it. Remove asks first, in the window's confirm.
- Save can always be pressed. The four boxes a run needs — name, model, base URL and key — say *This field is required.* under themselves when they are empty, and a base URL that is not one says so, so nothing is sent until they stand. The instructions may stay empty.
- The sidebar draws one hairline, on its right edge, so the window reads as two rooms with a card on the right.
- A document drags. A line under a row says it will land there, in that row's level, indented to that level so a shallow drop draws a longer line than a deep one. Dropping on a folder row puts it inside; the head of the tree puts it at the top; the room under the last row puts it last. One `PATCH` carries the new parent and the new position.
- The tree takes the drop at once and the request follows, so the next carry reads the order on screen. The row keeps its key, so the drawn rows spring to their new places.
- A carried row resting on a closed folder for 550 ms opens that folder, so a drop can aim inside it.
- A release anywhere ends a carry: on a row, on the header, or at the window edge.
- A folder a carried row would land in takes the selected fill while it is aimed at.
- A press is a carry only once the pointer travels, so a press that never moves is a click on the row it started on.
- A failed request says so in a toast centred over the window's foot, clear of the chat's field and the tree's own row: the sentence is read whole wherever the person was. A tree request's toast carries Retry; every toast carries a close mark and stays until the request works or the person dismisses it.
- A box of the settings form that cannot be sent as it stands says so under itself, in the danger colour, with its edge drawn to match: an address that is not one is answered at the base URL, not at the foot of the page, and it says what the box wants: must be a web address, starting with http:// or https://. The line goes as soon as the box is edited.
- A room that drops draws one line at the foot of the sidebar, Reconnecting..., and the line goes when the room answers again. A window with no document open has no room, so the foot stays quiet. A refusal draws Cannot open this document. instead, in the danger colour.
- Deleting a document takes its `document_update`, comment and `agent_edit_source` rows with it, through the foreign keys SQLite enforces.
- Deleting a folder takes the folders under it and their documents. The confirm names how many documents go.
- `state.json` in the data directory holds the open document, the open folders and the selected row, so the window comes back as it was left. A row or a folder the server no longer holds is dropped from it.

## Rules

- The client reads and writes through the API, never the database.
- A chat line names its writer from `GET /users`, and a writer the server does not list reads as Someone.
- A message goes to `POST /documents/:id/messages`, which answers 202. The run's reply arrives in the room like any other update, so a message needs no local echo.
- HTTP creates the document row. A room needs it, so a room never comes first.
- Names are trimmed and must not be empty. The server answers 400 to anything else.
- Two folders of one level never share a name: the server answers `Report`, then `Report 2`, and a rename onto a taken name takes the next free number.
- One order per level: folders first in `position` order, then the documents in `position` order. Both views send the number.
- A position is taken from the neighbours of the same kind. A folder beside a document never enters the midpoint, or a level that mixes the two would refuse the first place.
- A dropped document takes the midpoint between the documents it lands between, so one request moves it and nothing else is renumbered.
- A folder takes a place among folders, or moves into one, and never among documents. A folder row answers a carried folder with its top and bottom thirds to reorder. A carried document gets "inside" on its top two thirds and "the first place inside" on its foot.
- Type and colour come from Rune: `Kit::neutral` for the window, `tok::type_` for the pane. `crate::theme` holds the sizes the code names, and a view names a token and never a value. The rows keep 28 px with 4 of air between them, so the type moves and the hit areas do not.
- A chord lives in `keys.rs`, one entry per action: Rune's own spelling of the modifier, the key and the printed label. The menu and the window read that one entry, so a chord shown is a chord that runs.
- A dropped room retries by itself, and each attempt waits twice as long as the one before, up to five seconds. A refusal ends the retries, because the same attempt fails until the token or the document changes.
- Rune resolves the modifier per platform: the command key on a Mac, control elsewhere.

## Not now

- An Appearance page. It held one choice, the view the window opens on, and the pane has one view now, so the page had nothing left to ask.
- A title on the tree's rows for the whole path. The tree shows the level a row sits at and no more.
- A caret that survives a remote update with the undo history intact. The caret stays; the history does not.
- Undo across a reload. The editor keeps undo for the session; Yjs could carry one later.
- A trash. Delete is final, behind one confirm.
- A text size control. Rune carries the type scale, and the window names no size of its own.
- Remapping a chord. `keys.rs` holds the map, one entry per action, and no surface reads it for a choice yet.
- The row menu under test. The platform draws it, and a headless run cannot click it, so the chords carry the coverage and the menu shares their table.
- A tooltip on the header icons naming their chord. The chord reaches the accessibility tree and the menu, not a hover.
- A Settings entry in the tree. The bar's gear opens the page, so the foot of the tree holds the room's state alone and the tree's head keeps its makers.
- The gear drawn on the page it opens. That bar holds the way back and the page's name, and no mark stands where a press would do nothing.
- The nesting guide. The kit row steps in by its indent and draws no line per level, so a deep tree reads by indentation alone.
- The wash over a whole branch. The kit row paints one fill for the row it lands in, so the folder it takes is marked and its holders are not.
- A tint on the block an agent wrote. The pane is one field, and the field takes no hook per block.
- A key in the operating system's store. The form writes it to the local database in clear text, and the form says the key stays on this device.
