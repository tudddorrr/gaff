use rune::{El, Key, KeyEvent, Span, TextEdit, Tx, col, icon, row, text, text_input};
use rune_kit::Kit;

use crate::icons as marks;
use crate::ids::DocumentId;
use crate::screen::{DocumentHit, Screen, match_range};
use crate::text::{self as words, Message};
use crate::theme::{self, space};
use crate::tree::Row;

use super::document_row;
use super::markdown::{self, Block};

pub(super) const FIELD_KEY: &str = "palette-search";

const SNIPPET_BEFORE: usize = 40;
const SNIPPET_AFTER: usize = 48;

/// The matched words inside one document, with the text before and after them.
pub struct Snippet {
    pub before: String,
    pub matched: String,
    pub after: String,
}

/// The raw line where a document's body matched, and the block kind that settles it.
pub struct MatchedLine {
    pub kind: String,
    pub line: String,
}

/// One line of the palette: the document, the folders that hold it, and the text that matched.
pub struct Hit {
    pub document: DocumentHit,
    pub matched: Option<MatchedLine>,
    pub block: Option<String>,
}

/// The documents a query finds, in the tree's own order. An empty query finds every document.
pub fn hits(s: &Screen) -> Vec<Hit> {
    let query = s.search.text.trim().to_lowercase();
    let mut found = Vec::new();

    // Every document, not only the rows on screen: a folder that is closed holds documents a
    // person is looking for.
    for document in &s.documents {
        let path = s.path_of(&Row::Document(document.id.clone()));
        let hit = DocumentHit {
            id: document.id.clone(),
            title: document.title.clone(),
            path,
        };

        if document.title.to_lowercase().contains(&query) {
            found.push(Hit {
                document: hit,
                matched: None,
                block: None,
            });

            continue;
        }

        let Some(body) = s
            .search_matches
            .iter()
            .find(|hit| hit.document_id == document.id)
        else {
            continue;
        };

        found.push(Hit {
            document: hit,
            matched: Some(MatchedLine {
                kind: body.kind.clone(),
                line: body.line.clone(),
            }),
            block: body.block_id.clone(),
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
    let searching = s.search_pending();
    let chosen = s.search_at.min(hits.len().saturating_sub(1));
    let mut listed = col().key("hits").w_full().gap(space::XXS);

    if hits.is_empty() && !searching {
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
        let key = format!("hit/{}", hit.document.id.as_str());

        if let Some(matched) = hit.matched.as_ref() {
            let document = hit.document.id.clone();
            let block = hit.block.clone();
            let snippet = settled_snippet(k, matched, &s.search.text);

            listed = listed.child(body_row(
                k,
                &hit.document,
                &snippet,
                key,
                at == chosen,
                move |s: &mut Screen, tx: &mut Tx| {
                    open(s, &document, block.clone());
                    tx.instant();
                },
            ));
        } else {
            let document = hit.document.id.clone();

            listed = listed.child(document_row::row(
                k,
                key,
                &hit.document,
                at == chosen,
                theme::PALETTE * 0.6,
                move |s: &mut Screen, tx: &mut Tx| {
                    open(s, &document, None);
                    tx.instant();
                },
            ));
        }
    }

    if searching {
        listed = listed.child(
            row()
                .key("searching")
                .w_full()
                .h(theme::ROW_HEIGHT)
                .px(space::SM)
                .items_center()
                .child(
                    text(words::text(Message::Searching).into_owned())
                        .font(k.ty.ui)
                        .color(k.c.text_faint),
                ),
        );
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
                .key(FIELD_KEY)
                .label(words::text(Message::SearchDocuments).into_owned())
                .grow(1.0)
                .shrink()
                .color(k.c.text_base)
                .caret(k.c.text_base, k.selection())
                .placeholder(
                    words::text(Message::SearchDocuments).into_owned(),
                    k.c.text_faint,
                )
                .on_edit(|s: &mut Screen| &mut s.search)
                .on_input_change(|s: &mut Screen, _| s.search_changed()),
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

fn body_row(
    k: &Kit,
    document: &DocumentHit,
    snippet: &Snippet,
    key: String,
    active: bool,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    let base = row()
        .key(key)
        .w_full()
        .px(space::SM)
        .gap(space::SM)
        .radius(k.radius.sm)
        .role("button")
        .label(document.title.clone())
        .fill(match active {
            true => k.c.pressed,
            false => rune::Color::TRANSPARENT,
        })
        .on_press(press)
        .child(
            row()
                .h(space::XL)
                .items_center()
                .child(icon(&rune_kit::glyphs::FILE_TEXT, theme::font::SM).color(k.c.text_muted)),
        );

    let mut top = row()
        .w_full()
        .min_w(0.0)
        .gap(space::SM)
        .items_center()
        .child(
            text(document.title.clone())
                .font(k.ty.ui)
                .color(k.c.text_base)
                .max_w(theme::PALETTE * 0.5)
                .truncate(),
        );

    if !document.path.is_empty() {
        top = top.child(path_text(k, &document.path));
    }

    base.h(theme::SEARCH_ROW).py(space::XS).items_start().child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(space::XXS)
            .child(top)
            .child(snippet_text(k, snippet)),
    )
}

fn settled_line(k: &Kit, kind: &str, line: &str) -> String {
    let block = Block::from_name(kind).unwrap_or(Block::Text);

    if block == Block::Table {
        return markdown::parse_layout(line)
            .table
            .rows
            .first()
            .map(|cells| cells.join(" · "))
            .unwrap_or_default();
    }

    markdown::block_read(block, line, k).shown
}

fn clip_before(text: &str, max: usize) -> String {
    let count = text.chars().count();

    if count <= max {
        return text.to_string();
    }

    let mut out = String::from("…");

    out.extend(text.chars().skip(count - max));
    out
}

fn clip_after(text: &str, max: usize) -> String {
    let count = text.chars().count();

    if count <= max {
        return text.to_string();
    }

    let mut out: String = text.chars().take(max).collect();

    out.push('…');
    out
}

fn settled_snippet(k: &Kit, matched: &MatchedLine, query: &str) -> Snippet {
    let settled = settled_line(k, &matched.kind, &matched.line);
    let range = match_range(&settled, query.trim()).unwrap_or(0..0);

    Snippet {
        before: clip_before(&settled[..range.start], SNIPPET_BEFORE),
        matched: settled[range.clone()].to_string(),
        after: clip_after(&settled[range.end..], SNIPPET_AFTER),
    }
}

fn path_text(k: &Kit, path: &[String]) -> El {
    text(
        words::text(Message::Path {
            folders: path.to_vec(),
        })
        .into_owned(),
    )
    .font(k.ty.small)
    .color(k.c.text_faint)
    .truncate()
}

fn snippet_text(k: &Kit, snippet: &Snippet) -> El {
    let line = format!("{}{}{}", snippet.before, snippet.matched, snippet.after);
    let start = snippet.before.len();
    let end = start + snippet.matched.len();
    let spans = match end > start {
        true => vec![Span::new(start, end).color(k.c.text_accent).weight(500.0)],
        false => Vec::new(),
    };

    text(line)
        .font(k.ty.small)
        .color(k.c.text_muted)
        .w_full()
        .max_lines(1)
        .truncate()
        .spans(spans)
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
                let document = hit.document.id.clone();
                let block = hit.block.clone();

                open(s, &document, block);
            }

            tx.instant();

            true
        }
        _ => false,
    }
}

/// Shows the palette, empty, with the field ready.
pub fn start(s: &mut Screen, tx: &mut Tx) {
    s.search_reset();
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
    s.search_reset();
}

fn open(s: &mut Screen, document: &DocumentId, block: Option<String>) {
    let query = s.search.text.trim().to_string();

    close(s);
    s.choose_search_hit(document.clone(), block, query);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    fn shown(snippet: &Snippet) -> String {
        format!("{}{}{}", snippet.before, snippet.matched, snippet.after)
    }

    #[test]
    fn a_snippet_shows_the_settled_words_of_a_link() {
        let k = theme::kit(true);
        let line = MatchedLine {
            kind: "text".to_string(),
            line: "See [this is a link](https://example.com) now".to_string(),
        };
        let snippet = settled_snippet(&k, &line, "link");

        assert_eq!(shown(&snippet), "See this is a link now");
        assert_eq!(snippet.matched, "link");
    }

    #[test]
    fn a_table_snippet_shows_its_cells_without_pipes() {
        let k = theme::kit(true);
        let line = MatchedLine {
            kind: "table".to_string(),
            line: "| first | zebrafish |".to_string(),
        };
        let snippet = settled_snippet(&k, &line, "zebrafish");

        assert_eq!(shown(&snippet), "first · zebrafish");
        assert_eq!(snippet.matched, "zebrafish");
    }

    #[test]
    fn a_long_line_is_cut_around_the_match_with_ellipses() {
        let k = theme::kit(true);
        let line = MatchedLine {
            kind: "text".to_string(),
            line: format!("{} zanzibar {}", "x".repeat(80), "y".repeat(80)),
        };
        let snippet = settled_snippet(&k, &line, "zanzibar");

        assert!(snippet.before.starts_with('…'));
        assert!(snippet.after.ends_with('…'));
        assert_eq!(snippet.matched, "zanzibar");
    }
}
