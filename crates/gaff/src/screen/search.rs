use std::time::Duration;

use super::*;
use crate::ui::markdown::table::{parse_layout, raw_offset_to_cell};

pub(super) const SEARCH_WAIT: Duration = Duration::from_millis(150);

/// One document a title search finds, with the folders that hold it.
#[derive(Clone)]
pub struct DocumentHit {
    pub id: DocumentId,
    pub title: String,
    pub path: Vec<String>,
}

#[derive(Clone)]
pub struct PendingMatch {
    document: DocumentId,
    block: String,
    query: String,
}

pub(crate) fn match_range(text: &str, query: &str) -> Option<std::ops::Range<usize>> {
    let needle = query.to_lowercase();

    if needle.is_empty() {
        return Some(0..0);
    }

    let mut folded = String::new();
    let mut origin: Vec<(usize, usize)> = Vec::new();

    for (at, ch) in text.char_indices() {
        origin.push((folded.len(), at));

        for lower in ch.to_lowercase() {
            folded.push(lower);
        }
    }

    let found = folded.find(&needle)?;
    let end = found + needle.len();
    let start = origin
        .iter()
        .rev()
        .find(|(folded_at, _)| *folded_at <= found)
        .map_or(0, |(_, original)| *original);
    let stop = origin
        .iter()
        .find(|(folded_at, _)| *folded_at >= end)
        .map_or(text.len(), |(_, original)| *original);

    (text.is_char_boundary(start) && text.is_char_boundary(stop)).then_some(start..stop.max(start))
}

fn match_offset(text: &str, query: &str) -> Option<usize> {
    match_range(text, query).map(|range| range.start)
}

impl Screen {
    /// A query the palette holds just changed, so the server is asked again after the typing stops.
    pub fn search_changed(&mut self) {
        let query = self.search.text.trim().to_string();

        if query.is_empty() {
            self.search_load.cancel();
            self.search_matches.clear();

            return;
        }

        let Some(base) = self.base.clone() else {
            return;
        };

        self.search_load.request((base, query), |(base, query)| {
            sync::runtime().block_on(async { http::documents::search(&base, &query).await.ok() })
        });
    }

    /// Whether a non-empty query is still waiting for the server's body matches.
    pub fn search_pending(&self) -> bool {
        !self.search.text.trim().is_empty() && self.search_load.is_pending()
    }

    /// Drops the palette's matches and any pending match when the palette opens or closes.
    pub fn search_reset(&mut self) {
        self.search_load.cancel();
        self.search_matches.clear();
        self.pending_match = None;
    }

    /// Opens the document a palette row names, and lands in its matching block when the hit had one.
    pub fn choose_search_hit(
        &mut self,
        document: DocumentId,
        block: Option<String>,
        query: String,
    ) {
        self.open_document(document.clone());

        match block {
            Some(block) => {
                self.pending_match = Some(PendingMatch {
                    document,
                    block,
                    query,
                });
                self.jump_to_match();
            }
            None => self.pending_match = None,
        }
    }

    /// Moves the keyboard to the block a search hit names once the room holds that block.
    pub(super) fn jump_to_match(&mut self) -> bool {
        let Some(jump) = self.pending_match.clone() else {
            return false;
        };

        if self.open.as_ref() != Some(&jump.document) {
            return false;
        }

        let Some(block) = self.blocks.iter().find(|block| block.id == jump.block) else {
            if self.room_loaded {
                self.pending_match = None;
            }

            return false;
        };

        let at = match_offset(&block.edit.text, &jump.query).unwrap_or(0);

        self.pending_match = None;
        self.pending_scroll = Some(format!("wrap-{}", jump.block));
        self.match_space = true;

        if block.kind == Block::Table {
            let layout = parse_layout(&block.edit.text);
            let rows = layout.table.rows.len();
            let cols = layout.table.columns();

            for row in 0..rows {
                for col in 0..cols {
                    let Some(range) = layout.cell_range(row, col) else {
                        continue;
                    };

                    if range.start <= at && at <= range.end {
                        let cell = layout
                            .table
                            .rows
                            .get(row)
                            .and_then(|row| row.get(col))
                            .map(String::as_str)
                            .unwrap_or_default();
                        let caret = raw_offset_to_cell(cell, at - range.start);

                        self.focus_table_cell(&jump.block, row, col, Some(caret));

                        return true;
                    }
                }
            }

            self.focus_table_cell(&jump.block, 0, 0, None);

            return true;
        }

        if block.kind.has_field() {
            self.focus_block(&jump.block, at);
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::match_offset;

    #[test]
    fn a_match_lands_past_a_unicode_character_whose_lowercase_grows() {
        let text = "İstanbul notes";

        assert_eq!(match_offset(text, "NOTES"), Some("İstanbul ".len()));
    }
}
