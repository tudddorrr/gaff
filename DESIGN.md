---
version: alpha
name: Gaff
description: One window on a markdown document. Dark, two rooms and a chat card, one hue.
---

## Overview

A dark window with two rooms and a chat card: a folder tree at the left, the document in the middle, the chat card on the right edge. The window keeps its dark ground whatever the system's appearance says, because a person writes here for an hour at a time. Ink on charcoal, hairline edges, no ornament. The type is Rune's, the spacing is a 4 px grid, and the only bright thing on screen is the accent.

The window stays quiet because a person writes here for an hour at a time. Nothing moves that they did not move, and colour carries meaning and never decoration. The accent says where the live thing is: the caret, the link, the agent, the folder a carried row would land in. Red marks Delete in the confirm, a refusal and a failure.

The palette and the type are Rune's: `rune::tok` for the pane, `rune_kit::Kit::neutral` for the components. Sizes stay in `crate::theme`, and no palette value lives there.

## Colors

One hue, a blue deep enough to sit inside a dark window. Everything else is a grey of the same charcoal family, so a mark in the accent is the only bright point on screen. Rune's neutral kit resolves them, and the window names the token rather than the hex.

- **bg_accent:** the fill of a submit button such as Save.
- **submit_fg on bg_accent:** the one fill that carries a word, on Save.
- **page:** the window and the pane. The default ground.
- **bg_base:** the chat card, the tab in force, a held or hovered bar mark, a menu and the palette.
- **layer_01:** a surface lifted off the page, such as the delete confirm.
- **pressed:** the row in force, and the folder a carried row would land in.
- **border_base:** the one edge a panel draws, and the line under the pane bar.
- **text_base:** body and labels. Not white, so a white glyph still leads.
- **text_muted:** a tab not in force, a chat line's writer, and a secondary mark or label.
- **text_faint:** a caption, a marker, the placeholder.
- **text_accent:** an agent's name, a link's words, the drop marker and a mark the selection carries.
- **danger:** Delete in a confirm, a refusal, and a failure.
- **success:** what a check answered. The one green in the window, and the only place it is used.
- **scrim:** behind the confirm card, which dims the window while it stands.

## Typography

One family, resolved by Rune: Inter on every desktop platform it ships for, with the system's mono for code. Gaff ships no font file of its own.

Rune's kit carries the component type and `tok::type_` carries the pane's. The pane's markdown keeps six rungs, one step apart above the body size, so a heading never inverts. A row keeps 28 px with 4 between rows whatever the type does, so the area a pointer hits does not move.

```yaml
typography:
  xs:
    fontFamily: Inter
    fontSize: 12px
  sm:
    fontFamily: Inter
    fontSize: 14px
  md:
    fontFamily: Inter
    fontSize: 16px
  lg:
    fontFamily: Inter
    fontSize: 18px
  xl:
    fontFamily: Inter
    fontSize: 20px
  2xl:
    fontFamily: Inter
    fontSize: 24px
  3xl:
    fontFamily: Inter
    fontSize: 30px
  4xl:
    fontFamily: Inter
    fontSize: 36px
```

## Layout

Two rooms in a row, with the chat as a card on the right. The tree starts at 240 px and the chat at 320, and either stops at the same floor, 240. The pane takes what is left, and a drag on a divider sets both widths.

Every length is a multiple of 4, except the 2 px half step and the two strokes. One level of the tree steps in 16 px, which is the kit sidebar's own indent, so a child's mark lands under the name above it. A row is 28 px with 4 between rows, and the first line of the tree is one row tall, so the brand and the makers stand in the tree's own rhythm.

```yaml
spacing:
  xxs: 2px
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 20px
  indent: 16px
  row: 28px
  row-gap: 4px
  bar: 32px
  topbar: 44px
  doc: 720px
  tab: 160px
  palette: 560px
  palette-top: 120px
  sidebar: 240px
  chat: 320px
  panel-floor: 240px
  grip: 6px
  form: 480px
  dialog: 320px
```

## Elevation & Depth

Depth is one step of surface value, not a shadow: `page`, then `layer_01` for the card that stands over it. The sidebar draws one hairline, so the window reads as two rooms with a card on the right.

A menu is the platform's, so it takes the system's shadow and edge. A confirm card takes the kit's scrim behind it, and the scrim is the only place the window dims.

## Shapes

Two radii, from the kit: 4 px for a row, a field and a button, 8 px for the confirm card. Nothing is a pill.

Markers are strokes: 1 px for a hairline, 2 px for the line that says where a carried row lands.

```yaml
rounded:
  sm: 4px
  md: 8px
```

## Motion & Micro-interaction

Little moves, and what moves is a row finding its place. A row that lands springs from its old place to its new one, because the row keeps its key and the list carries the motion. A folder under a carried row opens after 550 ms of rest. A release ends the carry wherever it happens.

A dropped room retries at 500 ms, doubling each attempt to a ceiling of 5 s. A refusal ends the retries. A menu, a hover and a pane that opens arrive as the kit draws them.

## Interaction

A screen carries every affordance the product has. An action a person can take appears on screen, not only behind a right-click, a hover or a keyboard shortcut. A control never offers an action the product cannot do.

A menu or popover hangs from the bottom-left edge of what opens it: a control, the block a slash was typed in, the first selected word or the link's first word. It flips above its anchor when the window's foot leaves no room. When the full menu fits neither side, it shrinks to the roomier side and scrolls, so it never covers its anchor. The card keeps its place when its content changes.

A control keeps its shape when its state changes. A caret that swaps for a spinner, a row that gains a name, a field that opens: the box stays, and a mark beside text keeps its width.

Each task carries a budget. Creating is one gesture and a name, moving a row is one gesture, opening a document is one click. Two menus for one action, or a modal where inline works, is a defect.

A destructive action shows the way back, or asks before the act when there is no way back. A delete with no way back and no confirm is a dead end.

A request in flight shows its state. A failure shows a way forward, and offers no retry when retrying cannot fix it.

## Voice & Content Strategy

Every sentence the window shows is worded once, so a message never reads two ways. A refusal crosses the wire as a code and the client words it.

The copy is one person talking to another. No trade word, no word the app invented, no "we". A label names what a press does: New folder, New document, Rename, Delete, Retry. A name the person typed comes back as they typed it, and the server adds a number where a level would repeat one, so a folder arrives as `Report`, then `Report 2`.

A line in the chat carries its writer's name, and an agent's line marks that name with the accent and nothing else.

## Marks

Every mark comes from Tabler Icons, in one list: one family, drawn on a 24 grid with a 1.5 stroke, so a mark holds its weight beside a hairline. The kit draws its own glyphs, and the window hands the five it uses over to the same set when it starts, so a tree row and the rail beside it are one family.

## Components

Rows are the unit of the window, and they come from the kit: a mark, then a name, 4 px radius, and `pressed` for the row in force.

```yaml
components:
  window:
    backgroundColor: '{colors.page}'
  panel-edge:
    backgroundColor: '{colors.border-base}'
    width: 1px
  tree-row:
    textColor: '{colors.text-base}'
    height: 28px
  tree-row-selected:
    backgroundColor: '{colors.pressed}'
    textColor: '{colors.text-base}'
    height: 28px
  tree-caption:
    textColor: '{colors.text-faint}'
  drop-marker:
    backgroundColor: '{colors.bg-accent}'
    height: 2px
  topbar:
    backgroundColor: '{colors.page}'
    textColor: '{colors.text-base}'
    height: 44px
  tab:
    textColor: '{colors.text-muted}'
    height: 28px
    padding: 0px 12px
    rounded: '{rounded.sm}'
  tab-in-force:
    backgroundColor: '{colors.bg-base}'
    textColor: '{colors.text-base}'
  chat-card:
    backgroundColor: '{colors.bg-base}'
    rounded: '{rounded.sm}'
    padding: 8px
    margin: 8px
  chat-line-author:
    textColor: '{colors.text-muted}'
  chat-line-author-agent:
    textColor: '{colors.text-accent}'
  divider-grip:
    width: 6px
  document-divider:
    backgroundColor: '{colors.text-faint}'
    height: 1px
  dialog:
    backgroundColor: '{colors.layer-01}'
    rounded: '{rounded.md}'
```
