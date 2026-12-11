# The app

One window: a folder tree on the left, a document on the right. The tree comes from the HTTP API, the text from the room.

## How it works

- The server mints one local `User` on first boot and publishes its id under the URL in `server.url`. The client reads that line, so every document it creates has an owner and every room has an actor.
- Folders and documents are flat lists over HTTP: `GET` and `POST /folders`, `PATCH` and `DELETE /folders/:id`, and the same four for `/documents`. The client nests folders itself.
- A document is a row plus a room. `POST /documents` creates the row a room needs. Text never passes through HTTP.
- The pane carries its own bar: the document's name at its left end, the view switcher at its right, and a hairline under it for the width of the pane. The bar keeps the sidebar's inset above it and the height of the sidebar's brand row, so the name, the brand and the four icons stand on one line.
- The pane holds one view at a time. The switcher carries two marks, a pencil for the editor and an eye for the preview, and the one in force takes the accent on a grey fill. The preview is the view the pane opens on; the editor puts the source field in its place at the same width, so neither view ever sits beside the other. Both give their text the same 16 px inset, and the field carries that inset itself, so the pane adds none of its own. A pane with no document carries no bar.
- The source field is `Input::multiline` over a `String`. A change becomes a diff of the common prefix and the common suffix, so one keystroke appends one small update to the `Y.Text`.
- A remote update sets the pane text back, which replaces the field content. The caret lands at the end.
- The tree and the chat take a drag from their own edge, so a person sets how much room each holds. A drag stops at a width that still holds the words: 160 px for the tree, 240 for the chat, and the pane keeps whatever is left.
- The chat stands in a column on the right, and only beside a document that has a name. A document holds `Untitled` until a person names it, so a new document takes its room and its chat together. The column lists the room's lines, each under its writer's name, and an agent's line carries the accent colour on that name.
- The settings icon in the sidebar header puts a screen in place of the workspace, so the tree and the chat stand down while it holds. Its rail takes the tree's width, background and edge, and lists the pages as rows: a mark, then the name, and grey for the page in force. Escape, or the back mark at the rail's head, returns the window to where it stood.
- The Agents page holds the form: name, instructions, model, base URL, key. The key box opens blank and says whether a key is stored, because the server never sends one back, and the form says the key stays on this device. Save writes the profile and leaves the page in place.
- The Appearance page holds the view the window opens on, the preview or the editor. The choice lands in `state.json` at once, and the pane's switcher still changes the view for the session.
- The sidebar draws one hairline, on its right edge, and the chat draws one on its left, so the window reads as three panels and a divider between them is invisible until the pointer finds it.
- The sidebar shows folders that expand, with their documents under each. Every row draws its mark first, then its name, so a folder and a document at one level hold the same two columns. A level inside steps in by one indent and lands under the name above it. A folder's mark opens with the folder, so the shape says what a press will do. A folder and a document take the same type. A guide line under an open folder runs in that folder's mark column from the folder down to the row a drop would touch, one line per level, and only while that row is hovered or aimed at. A row past the pointer in the same level draws no guide. A row offers an open hand, and a closed one while it is carried. With no document at all, the pane offers one New document button.
- Three icon buttons in the sidebar header make a document, make a folder, and close every folder, in that order. The third leaves every row at its own level, and changes nothing on the server. The selected row names the level: under the selected folder, or beside the selected document, and at the root when nothing is selected. A press on any row selects it, and the selected row is the one drawn grey. A new folder arrives as a row named `New folder`, already open for typing.
- A folder row's context menu makes a folder or a document inside it, so the row under the pointer names the place.
- A row's menu holds one width, so the four actions read the same on a folder and on a document. Each action draws a mark, then its name, then its chord at the right edge, and the menu keeps a margin round them. A row highlights like a tree row does: the same corner, the same fill. A hairline stands above Delete, and Delete takes the danger colour.
- The window answers those chords with no menu open: New folder, New document, Rename and Delete. The chord acts on the selected row, which is the row the menu would act on.
- A new document does the same: the pane shows it and the tree takes its name. Its body opens as `# <title>`, written as the name is committed, so a document starts with the heading it is named by.
- The row's menu opens its name for typing. The field starts empty and shows the old name as a hint, so the first keystroke replaces it. It takes the type of the name it replaces, so the row keeps its size. Enter, or a press on any other row or control, sends the `PATCH`. The keyboard leaving the field for anything else puts the old name back. Escape on a row that was never named removes it. A press on a folder row opens or closes it, and a press on a document row opens the document.
- A carried row resting on a closed folder for 550 ms opens that folder, so a drop can aim inside it.
- A carried row shows its name in a small chip beside the pointer, set 8px away so it stays close but never under the cursor. It appears as soon as the press travels 4px, before any target is found.
- A landing that would leave the row where it already sits draws no mark: no line, no wash.
- A document drags. A line under a row says it will land there, in that row's level, drawn last so a nesting guide never cuts it, and indented to that level so a shallow drop draws a longer line than a deep one; dropping on a folder row always puts it inside — a document never lands above a folder, at any level — the header puts it at the head of the documents with the line drawn under the folders, and the room under the last row puts it last. One `PATCH` carries the new parent and the new position.
- The tree takes the drop at once and the request follows, so the next carry reads the order on screen.
- A row that lands slides from its old place into its new one over 180 ms, painted over what it passes. A press stops the slide.
- A release anywhere ends a carry: on a row, on the header, on the page, or at the window edge.
- A press is a carry only once it travels 4 px, and a release either finishes the carry or counts as a click on the row it started on, never both.
- The row's context menu renames it or deletes it. The server answers 409 to a folder that would move inside itself.
- The two maker chords answer the same as the header icons, so a chord shown in the menu and an icon in the header never disagree. The icons name their chord to a screen reader.
- A chord stays quiet while a name field or the delete confirm holds the keyboard, and Delete stays quiet while the document field is focused. A typed key then edits text, and never removes a row.
- A failed request puts one line above the tree with Retry beside it. The line stays until the request works or the person dismisses it.
- A room that drops draws one line at the foot of the sidebar, Reconnecting..., and the line goes when the room answers again. A refusal draws Cannot open this document. instead, in the danger colour.
- Deleting a document takes its `document_update`, comment and `agent_edit_source` rows with it, through the foreign keys SQLite enforces.
- Deleting a folder takes the folders under it and their documents. The confirm names how many documents go.
- `state.json` in the data directory holds the open document, the open folders, the selected row and the view the window opens on, so the window comes back as it was left. A row or a folder the server no longer holds is dropped from it.

## Rules

- The client reads and writes through the API, never the database.
- The pane shows the rendered text first. A person writes only after pressing the pencil mark, and the field takes the whole pane rather than a share of it.
- A chat line names its writer from `GET /users`, and a writer the server does not list reads as Someone.
- A message goes to `POST /documents/:id/messages`, which answers 202. The run's reply arrives in the room like any other update, so a message needs no local echo.
- HTTP creates the document row. A room needs it, so a room never comes first.
- Names are trimmed and must not be empty. The server answers 400 to anything else.
- Two folders of one level never share a name: the server answers `Report`, then `Report 2`, and a rename onto a taken name takes the next free number.
- One order per level: folders first in `position` order, then the documents in `position` order. Both views send the number.
- A position is taken from the neighbours of the same kind. A folder beside a document never enters the midpoint, or a level that mixes the two would refuse the first place.
- A dropped document takes the midpoint between the documents it lands between, so one request moves it and nothing else is renumbered.
- A folder takes a place among folders, or moves into one, and never among documents. A folder row answers a carried folder with its top and bottom thirds to reorder. A carried document gets "inside" on its top two thirds and "the first place inside" on its foot.
- Type comes from the `font` table: 16 px for the document, 14 px for the sidebar and its labels, 12 px for captions, and six heading levels one rung apart above the document size. A view names a token, never a size, and the rows keep 32 px, so the type moves and the hit areas do not.
- The line a folder draws always sits under that folder row, never above it.
- The folder that would take a carried row, and every row of it in sight, is washed in a faint accent, drawn as one block: rounded at its two ends and square between them. A folder offers neither itself nor anything it holds.
- A new row takes one past its last sibling as `position`.
- A chord lives in `keys.rs`, one entry per action: the modifier, the key and the printed glyph. The menu and the window read that one entry, so a chord shown is a chord that runs.
- A dropped room retries by itself, and each attempt waits twice as long as the one before, up to five seconds. A refusal ends the retries, because the same attempt fails until the token or the document changes.
- macOS takes the command key, Windows and Linux take control, chosen at build time from the target. A glyph sits beside its key, so a signpost cannot drift from the key it runs.

## Not now

- Drag to move. A folder picker in the context menu covers a tree this small.
- A caret that survives a remote update. The pane holds a `String`, so the answer arrives at the end of the text.
- Undo across a reload. Freya's editor keeps undo for the session; Yjs could carry one later.
- A trash. Delete is final, behind one confirm.
- A text size control. The type is fixed in the theme, and the Appearance page holds one choice only.
- Remapping a chord. `keys.rs` holds the map, one entry per action, and no surface reads it for a choice yet.
- Arrow keys inside an open menu. Freya gives a menu its own focus, and its rows answer the pointer only.
- A tooltip on the header icons naming their chord. The chord reaches the accessibility tree and the menu, not a hover.
- A size that follows the operating system. Freya 0.5 scales the window by the display factor, and sends no text-only setting.
- A chat that follows the newest line. A line arrives below the fold, and a person scrolls.
- A tint on the block an agent wrote. `MarkdownViewer` takes no hook per block, so this needs a renderer of our own.
- A key in the operating system's store. The form writes it to the local database in clear text, and the form says the key stays on this device.
