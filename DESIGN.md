---
version: alpha
name: gaff
description: One window on a markdown document. Dark, three panels wide, one hue.
---

## Overview

A dark window split in three: a folder tree at the left, the document at the right, the chat at the right edge. Ink on charcoal, hairline edges, no ornament. The type is the system's, the spacing is a 4 px grid, and the only bright thing on screen is the accent.

The window stays quiet because a person writes here for an hour at a time. Nothing moves that they did not move, and colour carries meaning and never decoration. The accent says where the live thing is: the caret, the link, the agent, the view in force. Red speaks once, on Delete.

`crates/gaff/src/theme.rs` holds every value below. A view names a token and never a raw value. `design_md_names_what_the_theme_holds` fails when a number here drifts from the code.

## Colors

One hue, a blue deep enough to sit inside a dark window. Everything else is a grey of the same charcoal family, so a mark in the accent is the only bright point on screen.

- **primary (#5678D6):** the accent. The drop marker, the focus ring, a link, the name on an agent's line, the view in force.
- **primary-fill (#4E6ECC):** the accent one step darker, for the one fill that carries a white word. Save, Send and Delete.
- **canvas (#181818):** the window, the pane, the menu sheet. The default ground.
- **raised (#1F1F22):** a surface lifted off the canvas. The confirm card and a button.
- **selected (#2D2D34):** the row under the pointer and the row in force.
- **hairline (#2B2B30):** the one edge a panel draws, and the line under the pane bar.
- **guide (#3A3A42):** the nesting guide. Lighter than the panel and the selected row, so it shows over both.
- **text (#E4E4E7):** body and labels. Not white, so a white glyph still leads.
- **muted (#808088):** a caption, the placeholder, the page not in force.
- **primary-wash (#5678D61A):** the wash a folder paints while a carried row would land inside it.
- **on-primary (#FFFFFF):** the only text that sits on the accent.
- **scrim (#00000096):** behind the confirm card. A press on it cancels.
- **danger (#E26C6C):** Delete in a row menu, and the line that says a document will not open.

```yaml
colors:
  primary: '#5678D6'
  primary-fill: '#4E6ECC'
  canvas: '#181818'
  raised: '#1F1F22'
  selected: '#2D2D34'
  hairline: '#2B2B30'
  guide: '#3A3A42'
  text: '#E4E4E7'
  muted: '#808088'
  primary-wash: '#5678D61A'
  on-primary: '#FFFFFF'
  scrim: '#00000096'
  danger: '#E26C6C'
```

## Typography

One family: the system's. Freya resolves it per platform, so the window sets `.AppleSystemUIFont` on macOS, Segoe UI on Windows, Ubuntu on Linux, and Noto Sans as the fallback. gaff ships no font file and sets no weight.

The scale runs 12 to 36 in six rungs. The document sets 16 px, the tree and its labels 14, a caption 12. A heading steps one rung at a time above the document size, so the order never inverts. A row keeps 32 px whatever the type does, so the area a pointer hits does not move.

```yaml
typography:
  xs:
    fontFamily: System UI
    fontSize: 12px
  sm:
    fontFamily: System UI
    fontSize: 14px
  md:
    fontFamily: System UI
    fontSize: 16px
  lg:
    fontFamily: System UI
    fontSize: 18px
  xl:
    fontFamily: System UI
    fontSize: 20px
  2xl:
    fontFamily: System UI
    fontSize: 24px
  3xl:
    fontFamily: System UI
    fontSize: 30px
  4xl:
    fontFamily: System UI
    fontSize: 36px
```

## Layout

Three panels in a row, each with its own edge. The tree starts at 240 px and stops at 160. The chat starts at 320 and stops at 240. The pane takes what is left, and a drag on a divider sets both widths.

Every length is a multiple of 4, except the 2 px half step and the two strokes. One level of the tree steps in 20 px, so a child's mark lands under the name above it. A row is 32 px and so is the bar over a pane, which keeps the branch name, the document name and the view switcher on one line.

```yaml
spacing:
  xxs: 2px
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 20px
  indent: 20px
  row: 32px
  bar: 32px
  sidebar: 240px
  sidebar-floor: 160px
  chat: 320px
  chat-floor: 240px
```

## Elevation & Depth

Depth is one step of surface value, not a shadow: `canvas`, then `raised` for the card that stands over it. Panels divide with a hairline, so the window reads as three rooms and the divider between them is invisible until the pointer finds it.

A menu is the one thing that floats. It takes the theme's shadow and a hairline edge, so it reads as a sheet over the canvas. A confirm card takes a scrim at 59% black behind it, and the scrim is the only place the window dims.

## Shapes

Two radii. 4 px for a row, a menu row, a field, a button and the wash on a drop target. 8 px for the menu sheet and the confirm card. Nothing is a pill.

The document's source field takes no radius of its own, because it fills the pane and its corners are the pane's. Markers are strokes: 1 px for a hairline, 2 px for the line that says where a carried row lands.

```yaml
rounded:
  sm: 4px
  md: 8px
```

## Motion & Micro-interaction

Little moves, and what moves is a row finding its place. A row that lands slides from its old place to its new one over 180 ms, painted over what it passes, and a press stops the slide. A folder under a carried row opens after 550 ms of rest. A carry begins at 4 px of travel, so a click is never a drag.

A dropped room retries at 500 ms, doubling each attempt to a ceiling of 5 s. A refusal ends the retries. A menu, a hover and a swap between the editor and the preview arrive at once, with no fade.

## Voice & Content Strategy

Every sentence the window shows comes from `crates/gaff/src/text.rs`, one `Message` per sentence, so a message never reads two ways. A refusal crosses the wire as a code, never as a sentence, and the client words it.

The copy is one person talking to another. No trade word, no word the app invented, no "we". A label names what a press does: New folder, New document, Rename, Delete, Retry. A name the person typed comes back as they typed it, and the server adds a number where a level would repeat one, so a folder arrives as `Report`, then `Report 2`.

A line in the chat carries its writer's name, and an agent's line marks that name with the accent and nothing else.

## Components

Rows are the unit of the window, so the tree, the menu and the settings rail share one shape: a mark, then a name, 4 px radius, and `selected` for the row under the pointer or in force.

```yaml
components:
  window:
    backgroundColor: '{colors.canvas}'
  panel-edge:
    backgroundColor: '{colors.hairline}'
    width: 1px
  tree-row:
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
    height: 32px
  tree-row-selected:
    backgroundColor: '{colors.selected}'
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
    height: 32px
  tree-row-field:
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
    padding: 0px 4px
    height: 32px
  tree-guide:
    backgroundColor: '{colors.guide}'
    width: 1px
  tree-caption:
    textColor: '{colors.muted}'
    typography: '{typography.xs}'
  drop-target:
    backgroundColor: '{colors.primary-wash}'
    rounded: '{rounded.sm}'
  drop-marker:
    backgroundColor: '{colors.primary}'
    height: 2px
  pane-bar:
    backgroundColor: '{colors.canvas}'
    textColor: '{colors.text}'
    typography: '{typography.lg}'
    height: 32px
  view-switch:
    backgroundColor: '{colors.hairline}'
    textColor: '{colors.text}'
    rounded: '{rounded.sm}'
  view-switch-in-force:
    backgroundColor: '{colors.selected}'
    rounded: '{rounded.sm}'
  link:
    textColor: '{colors.primary}'
    typography: '{typography.md}'
  menu:
    backgroundColor: '{colors.canvas}'
    rounded: '{rounded.md}'
    padding: 8px
  menu-row:
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
  menu-row-hover:
    backgroundColor: '{colors.selected}'
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
  menu-row-delete:
    textColor: '{colors.danger}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
  button:
    backgroundColor: '{colors.raised}'
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
    padding: 8px 16px
  button-primary:
    backgroundColor: '{colors.primary-fill}'
    textColor: '{colors.on-primary}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
    padding: 8px 16px
  field:
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
  field-placeholder:
    textColor: '{colors.muted}'
    typography: '{typography.sm}'
  confirm-card:
    backgroundColor: '{colors.raised}'
    rounded: '{rounded.md}'
    padding: 16px
  confirm-scrim:
    backgroundColor: '{colors.scrim}'
  chat-line:
    textColor: '{colors.text}'
    typography: '{typography.sm}'
  chat-writer:
    textColor: '{colors.muted}'
    typography: '{typography.xs}'
  chat-writer-agent:
    textColor: '{colors.primary}'
    typography: '{typography.xs}'
  rail-row:
    textColor: '{colors.text}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
    height: 32px
  rail-row-in-force:
    textColor: '{colors.muted}'
    typography: '{typography.sm}'
    rounded: '{rounded.sm}'
    height: 32px
```

## Do's and Don'ts

- Do name a role from the theme for a colour and a length. A raw value in a view fails `ui_names_no_raw_value`, and the value sits in one place for a reason.
- Do take a length from the 4 grid, and a type size from the type scale. Type is the one thing off the grid.
- Do give a thing that plays a role twice the same token both times: a tree row and a menu row, a field and the name it replaces, a folder and a document at one level.
- Do check a pair before painting words on a fill. The accent clears a white word only when it steps down to `primary-fill`, where the ratio is 4.74:1. On the canvas the accent itself measures 4.27:1, so it suits a mark, a marker, a focus ring and a short link, not a paragraph.
- Don't add a hue, a gradient or a shadow to lift a panel. Raise the surface by one step.
- Don't round a corner past 8 px, and don't round the document's own field.
- Don't write a sentence in a view or in the server. Add a `Message` to `text.rs`.
- Don't size a row to its content. A row is 32 px, and the type moves inside it.
