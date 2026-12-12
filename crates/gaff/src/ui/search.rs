use rune::{El, Key, KeyEvent, TextEdit, Tx, col, icon, row, text, text_input};
use rune_kit::Kit;

use crate::icons as marks;
use crate::ids::DocumentId;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space};
use crate::tree::Row;

/// One line of the palette: the document, and the folder that holds it.
pub struct Hit {
    pub document: DocumentId,
    pub name: String,
    pub folder: Option<String>,
}

/// The documents a query finds, in the tree's own order. An empty query finds every document.
pub fn hits(s: &Screen) -> Vec<Hit> {
    let query = s.search.text.trim().to_lowercase();
    let mut found = Vec::new();

    // Every document, not only the rows on screen: a folder that is closed holds documents a
    // person is looking for.
    for document in &s.documents {
        if !document.title.to_lowercase().contains(&query) {
            continue;
        }

        let folder = s
            .parent_of(&Row::Document(document.id.clone()))
            .and_then(|id| {
                s.folders
                    .iter()
                    .find(|folder| folder.id == id)
                    .map(|folder| folder.name.clone())
            });

        found.push(Hit {
            document: document.id.clone(),
            name: document.title.clone(),
            folder,
        });
    }

    found
}

/// The search palette: a field over a list of the documents that match, floating over the window.
pub fn palette(s: &Screen, k: &Kit) -> Option<El> {
    if !s.searching {
        return None;
    }

    let hits = hits(s);
    let chosen = s.search_at.min(hits.len().saturating_sub(1));
    let mut listed = col().key("hits").w_full().gap(space::XXS);

    if hits.is_empty() {
        listed = listed.child(
            row()
                .key("no-hits")
                .h(theme::ROW_HEIGHT)
                .px(space::SM)
                .items_center()
                .child(
                    text(words::text(Message::NoMatch).into_owned())
                        .font(k.ty.ui)
                        .color(k.c.text_faint),
                ),
        );
    }

    for (at, hit) in hits.iter().take(theme::HITS).enumerate() {
        listed = listed.child(hit_row(k, hit, at == chosen));
    }

    let field = row()
        .key("palette-input")
        .w_full()
        .h(theme::PALETTE_INPUT)
        .px(space::LG)
        .gap(space::MD)
        .items_center()
        .border_sides([0.0, 0.0, theme::stroke::HAIRLINE, 0.0], k.c.border_base)
        .child(icon(&marks::SEARCH, theme::font::MD).color(k.c.text_muted))
        .child(
            text_input(&s.search, k.ty.ui)
                .key("palette-search")
                .label(words::text(Message::SearchDocuments).into_owned())
                .grow(1.0)
                .shrink()
                .color(k.c.text_base)
                .caret(k.c.text_base, k.selection())
                .placeholder(
                    words::text(Message::SearchDocuments).into_owned(),
                    k.c.text_faint,
                )
                .on_edit(|s: &mut Screen| &mut s.search),
        );

    let panel = col()
        .key("palette")
        .w(theme::PALETTE)
        .radius(k.radius.md)
        .border(theme::stroke::HAIRLINE, k.c.border_base)
        .fill(k.c.bg_base)
        .clip_rounded(k.radius.md)
        .child(field)
        .child(
            col()
                .key("palette-list")
                .w_full()
                .padding(space::SM)
                .child(listed),
        )
        .on_key_preview(|s: &mut Screen, event: &KeyEvent, tx: &mut Tx| keys(s, event, tx));

    Some(
        // Pinned to the window's own corner: the root lays its overlay children out after the
        // body, so a scrim that flowed would stand beside it instead of over it.
        row()
            .key("search-scrim")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .justify_center()
            .items_start()
            .pt(theme::PALETTE_TOP)
            .fill(k.c.scrim)
            .on_press(|s: &mut Screen, tx: &mut Tx| {
                close(s);
                tx.instant();
            })
            .child(panel),
    )
}

fn hit_row(k: &Kit, hit: &Hit, active: bool) -> El {
    let mut line = row()
        .key(format!("hit/{}", hit.document.as_str()))
        .w_full()
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .gap(space::SM)
        .items_center()
        .radius(k.radius.sm)
        .role("button")
        .label(hit.name.clone())
        .fill(match active {
            true => k.c.pressed,
            false => rune::Color::TRANSPARENT,
        })
        .on_press({
            let document = hit.document.clone();

            move |s: &mut Screen, tx: &mut Tx| {
                open(s, &document);
                tx.instant();
            }
        })
        .child(icon(&rune_kit::glyphs::FILE_TEXT, theme::font::SM).color(k.c.text_muted))
        .child(
            text(hit.name.clone())
                .font(k.ty.ui)
                .color(k.c.text_base)
                .max_w(theme::PALETTE * 0.6)
                .truncate(),
        );

    if let Some(folder) = &hit.folder {
        line = line.child(
            text(folder.clone())
                .font(k.ty.small)
                .color(k.c.text_faint)
                .truncate(),
        );
    }

    line
}

// The palette owns the keys while it shows: the arrows move, Enter opens, Escape puts it away.
fn keys(s: &mut Screen, event: &KeyEvent, tx: &mut Tx) -> bool {
    let count = hits(s).len().min(theme::HITS);

    match event.key {
        Key::Escape => {
            close(s);
            tx.instant();

            true
        }
        Key::Down if count > 0 => {
            s.search_at = (s.search_at + 1).min(count - 1);
            tx.instant();

            true
        }
        Key::Up if count > 0 => {
            s.search_at = s.search_at.saturating_sub(1);
            tx.instant();

            true
        }
        Key::Enter => {
            if let Some(hit) = hits(s).get(s.search_at.min(count.saturating_sub(1))) {
                let document = hit.document.clone();

                open(s, &document);
            }

            tx.instant();

            true
        }
        _ => false,
    }
}

/// Shows the palette, empty, with the field ready.
pub fn start(s: &mut Screen, tx: &mut Tx) {
    s.searching = true;
    s.search = TextEdit::default();
    // The field opens holding the keyboard, so the first letter is the query's first letter.
    s.search.focused = true;
    s.search_at = 0;
    tx.instant();
}

pub fn close(s: &mut Screen) {
    s.searching = false;
    s.search = TextEdit::default();
    s.search.focused = false;
    s.search_at = 0;
}

fn open(s: &mut Screen, document: &DocumentId) {
    close(s);
    s.open_document(document.clone());
}
