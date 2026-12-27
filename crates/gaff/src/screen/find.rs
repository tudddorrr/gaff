use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;

use rune::{Key, KeyEvent, Tx};

use super::*;

/// One visible match in the document. Table matches carry the cell and offsets inside its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindMatch {
    pub block: String,
    pub from: usize,
    pub to: usize,
    pub cell: Option<(usize, usize)>,
    pub replaceable: bool,
}

#[derive(Clone)]
pub(super) struct FindBack {
    block: String,
    anchor: usize,
    focus: usize,
    cell: Option<(usize, usize)>,
}

impl Screen {
    /// Opens the find bar, with selected words or the previous query, and keeps the keyboard there.
    pub fn open_find(&mut self) {
        if self.open.is_none() {
            return;
        }

        let query = self
            .selected_visible_text()
            .unwrap_or_else(|| self.find_query.text.clone());

        self.find_open = true;
        self.find_replace_open = false;
        self.find_query = TextEdit::new(&query);
        let len = self.find_query.text.len();

        self.find_query.focused = true;
        self.find_query.set_selection(0, len);
        self.find_replacement.focused = false;
        self.find_at = 0;
        self.focus_find = true;
        self.focus_find_replace = false;
        self.pending_focus = None;
        self.find_back = self.capture_find_back();
        self.recompute_find(false);
        self.find_need_scroll = !self.find_matches.is_empty();
    }

    pub fn can_toggle_find(&self, title_focused: bool) -> bool {
        self.open.is_some()
            && !self.settings
            && !self.searching
            && self.confirm.is_none()
            && self.form.is_none()
            && self.edit.is_none()
            && self.linking.is_none()
            && self.code_title_block.is_none()
            && self.code_language.is_none()
            && self.renaming.is_none()
            && !title_focused
    }

    pub fn toggle_find(&mut self) {
        if self.find_open {
            self.close_find();
        } else {
            self.open_find();
        }
    }

    /// Closes the find bar and gives the caret back to the block it came from.
    pub fn close_find(&mut self) {
        if !self.find_open {
            return;
        }

        self.find_open = false;
        self.find_query.focused = false;
        self.find_replacement.focused = false;
        self.find_replace_open = false;
        self.find_matches.clear();
        self.find_at = 0;
        self.find_need_scroll = false;
        self.focus_find = false;
        self.focus_find_replace = false;
        self.find_seen.clear();
        self.find_digest = 0;

        if let Some(back) = self.find_back.take() {
            self.restore_find_back(back);
        }
    }

    /// Toggles the replace row and moves the keyboard to the field it opens.
    pub fn toggle_find_replace(&mut self) {
        self.find_replace_open = !self.find_replace_open;
        self.focus_find_replace = self.find_replace_open;
        self.focus_find = !self.find_replace_open;
    }

    /// Moves the active match by one, wrapping at both ends.
    pub fn find_step(&mut self, by: isize) {
        if !self.find_open || self.find_matches.is_empty() {
            return;
        }

        let count = self.find_matches.len() as isize;

        self.find_at = (self.find_at as isize + by).rem_euclid(count) as usize;
        self.find_need_scroll = true;
    }

    /// Recomputes matches when the query or the document changed, keeping the active match near
    /// where it stood while the document edits.
    pub fn settle_find(&mut self) -> bool {
        if !self.find_open {
            return false;
        }

        let query = self.find_query.text.clone();
        let query_changed = query != self.find_seen;
        let digest = self.find_digest_now();

        if !query_changed && digest == self.find_digest {
            return false;
        }

        self.recompute_find(!query_changed);

        if query_changed {
            self.find_at = 0;
            self.find_need_scroll = !self.find_matches.is_empty();
        }

        true
    }

    pub fn take_find_scroll(&mut self) -> bool {
        std::mem::take(&mut self.find_need_scroll)
    }

    pub fn forget_find_back(&mut self) {
        self.find_back = None;
    }

    /// Centres the active match in the document's scroll viewport.
    pub fn scroll_find(&self, tx: &mut Tx) {
        let Some(found) = self.find_matches.get(self.find_at) else {
            return;
        };

        tx.scroll_center_highlight_unless_visible_in_instant(
            "doc-scroll",
            format!("wrap-{}", found.block),
            "find-current",
        );
    }

    /// The raw ranges of the matches in one block or table cell, flagged when active.
    pub fn find_marks(
        &self,
        block: &str,
        cell: Option<(usize, usize)>,
    ) -> Vec<(Range<usize>, bool)> {
        if !self.find_open {
            return Vec::new();
        }

        self.find_matches
            .iter()
            .enumerate()
            .filter(|(_, found)| found.block == block && found.cell == cell)
            .map(|(index, found)| (found.from..found.to, index == self.find_at))
            .collect()
    }

    /// Replaces the active match or every match and answers how many changed.
    pub fn find_replace(&mut self, all: bool, tx: &mut Tx) -> Option<usize> {
        let replacement = self.find_replacement.text.clone();
        let targets: Vec<FindMatch> = match all {
            true => self
                .find_matches
                .iter()
                .filter(|found| found.replaceable)
                .cloned()
                .collect(),
            false => match self.find_matches.get(self.find_at) {
                Some(found) if found.replaceable => vec![found.clone()],
                _ => return None,
            },
        };

        if targets.is_empty() {
            return None;
        }

        let first = targets[0].clone();
        let anchor_block = self
            .blocks
            .iter()
            .position(|block| block.id == first.block)
            .unwrap_or(0);
        let active_len = replacement.len();

        self.close_typing_run();

        let ids: Vec<String> = {
            let mut ids = Vec::new();

            for found in &targets {
                if !ids.contains(&found.block) {
                    ids.push(found.block.clone());
                }
            }

            ids
        };
        let mut changed = false;
        let mut replaced = 0usize;

        for id in ids {
            let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
                continue;
            };

            if self.block_locked(index) {
                continue;
            }

            let mut ranges: Vec<&FindMatch> =
                targets.iter().filter(|found| found.block == id).collect();
            let block = &mut self.blocks[index];

            if block.kind == Block::Table {
                let mut table = markdown::parse_layout(&block.edit.text).table;

                ranges.sort_by(|a, b| {
                    let ac = a.cell.unwrap_or((0, 0));
                    let bc = b.cell.unwrap_or((0, 0));

                    (bc.0, bc.1, b.from).cmp(&(ac.0, ac.1, a.from))
                });

                let mut touched = false;

                for found in ranges {
                    let (row, col) = found.cell.unwrap_or((0, 0));
                    let Some(cell) = table.rows.get_mut(row).and_then(|row| row.get_mut(col))
                    else {
                        continue;
                    };
                    let len = cell.len();
                    let (from, to) = (found.from.min(len), found.to.min(len));

                    if from >= to {
                        continue;
                    }

                    cell.replace_range(from..to, &replacement);
                    replaced += 1;
                    touched = true;
                }

                if touched {
                    changed |= amend_block(block, table.serialize());
                }
            } else {
                ranges.sort_by_key(|found| std::cmp::Reverse(found.from));

                let mut next = block.edit.text.clone();

                for found in ranges {
                    let len = next.len();
                    let (from, to) = (found.from.min(len), found.to.min(len));

                    if from >= to {
                        continue;
                    }

                    next.replace_range(from..to, &replacement);
                    replaced += 1;
                }

                changed |= amend_block(block, next);
            }
        }

        if !changed || replaced == 0 {
            return None;
        }

        self.clear_selection();
        self.menu_closed = true;
        self.menu_ready = false;
        self.menu_spot.set(None);
        self.menu_seen = self.selection_signature();
        tx.clear_text_selection();
        self.reconcile_table_edit();
        self.recompute_after_replace(&first, anchor_block, active_len, all);
        Some(replaced)
    }

    /// Replaces matches, closes the bar and offers Undo in a toast for the count that changed.
    pub fn replace_with_notice(&mut self, all: bool, tx: &mut Tx) -> bool {
        let Some(count) = self.find_replace(all, tx) else {
            return false;
        };

        self.close_find();
        self.notice = Some(Notice::undo(
            crate::text::text(Message::Replaced { count }).into_owned(),
        ));
        true
    }

    fn recompute_after_replace(
        &mut self,
        first: &FindMatch,
        anchor_block: usize,
        active_len: usize,
        all: bool,
    ) {
        let query = self.find_query.text.clone();

        self.find_seen = query.clone();
        self.find_digest = self.find_digest_now();
        self.find_matches = self.compute_matches(&query);
        self.find_need_scroll = !self.find_matches.is_empty();

        if self.find_matches.is_empty() {
            self.find_at = 0;

            return;
        }

        if all {
            self.find_at = 0;

            return;
        }

        let row = first.cell.map_or(0, |cell| cell.0);
        let col = first.cell.map_or(0, |cell| cell.1);
        let threshold = first.from + active_len;
        let next = self.find_matches.iter().position(|found| {
            let order = self
                .blocks
                .iter()
                .position(|block| block.id == found.block)
                .unwrap_or(usize::MAX);

            if order != anchor_block {
                return order > anchor_block;
            }

            let (next_row, next_col) = found.cell.unwrap_or((0, 0));

            next_row > row
                || (next_row == row
                    && (next_col > col || (next_col == col && found.from >= threshold)))
        });

        self.find_at = next.unwrap_or(0);
    }

    fn recompute_find(&mut self, keep_current: bool) {
        let query = self.find_query.text.clone();
        let previous = self.find_matches.get(self.find_at).cloned();

        self.find_seen = query.clone();
        self.find_digest = self.find_digest_now();
        self.find_matches = self.compute_matches(&query);

        if self.find_matches.is_empty() {
            self.find_at = 0;

            return;
        }

        if !keep_current {
            self.find_at = 0;

            return;
        }

        if let Some(previous) = previous {
            let found = self
                .find_matches
                .iter()
                .position(|found| {
                    found.block == previous.block
                        && found.cell == previous.cell
                        && found.from == previous.from
                })
                .or_else(|| {
                    self.find_matches.iter().position(|found| {
                        found.block == previous.block
                            && found.cell == previous.cell
                            && found.from >= previous.from
                    })
                })
                .unwrap_or(0);

            self.find_at = found.min(self.find_matches.len() - 1);

            return;
        }

        self.find_at = self.find_at.min(self.find_matches.len() - 1);
    }

    fn compute_matches(&self, query: &str) -> Vec<FindMatch> {
        if query.is_empty() {
            return Vec::new();
        }

        let kit = crate::theme::kit(true);
        let fold = rune_kit::search::Fold::default();
        let mut out = Vec::new();

        for block in &self.blocks {
            if matches!(block.kind, Block::Image | Block::Video | Block::Divider) {
                continue;
            }

            if block.kind == Block::Table {
                let layout = markdown::parse_layout(&block.edit.text);
                let rows = layout.table.rows.len();
                let cols = layout.table.columns();

                for row in 0..rows {
                    for col in 0..cols {
                        let cell = layout
                            .table
                            .rows
                            .get(row)
                            .and_then(|row| row.get(col))
                            .cloned()
                            .unwrap_or_default();

                        if cell.is_empty() {
                            continue;
                        }

                        let read = markdown::block_read(Block::Text, &cell, &kit);

                        gather_matches(
                            &mut out,
                            &block.id,
                            Some((row, col)),
                            &read,
                            &cell,
                            query,
                            &fold,
                        );
                    }
                }

                continue;
            }

            let read = markdown::block_read_code_language(
                block.kind,
                &block.edit.text,
                &kit,
                block.code_language.as_deref(),
            );

            gather_matches(
                &mut out,
                &block.id,
                None,
                &read,
                &block.edit.text,
                query,
                &fold,
            );
        }

        out
    }

    fn find_digest_now(&self) -> u64 {
        let mut hasher = DefaultHasher::new();

        for block in &self.blocks {
            block.id.hash(&mut hasher);
            block.kind.name().hash(&mut hasher);
            block.edit.text.hash(&mut hasher);
            block.code_language.hash(&mut hasher);
        }

        hasher.finish()
    }

    fn selected_visible_text(&self) -> Option<String> {
        let raw = if !self.chosen.is_empty() {
            self.selection_text.clone()
        } else if let Some(edit) = self
            .table_edit
            .as_ref()
            .filter(|edit| edit.edit.anchor != edit.edit.focus)
        {
            let (anchor, focus) = (
                edit.edit.anchor.min(edit.edit.focus),
                edit.edit.anchor.max(edit.edit.focus),
            );

            self.visible_slice(Block::Text, &edit.edit.text, anchor..focus)?
        } else {
            let block = self.focused()?;
            let (anchor, focus) = (
                block.edit.anchor.min(block.edit.focus),
                block.edit.anchor.max(block.edit.focus),
            );

            if anchor == focus {
                return None;
            }

            self.visible_slice(block.kind, &block.edit.text, anchor..focus)?
        };

        let flat = raw.replace(['\n', '\r'], " ");
        let trimmed = flat.trim().to_string();

        (!trimmed.is_empty()).then_some(trimmed)
    }

    fn visible_slice(&self, kind: Block, text: &str, raw: Range<usize>) -> Option<String> {
        let kit = crate::theme::kit(true);
        let read = markdown::block_read(kind, text, &kit);
        let range = read.shown_range(raw);

        read.shown.get(range).map(str::to_string)
    }

    fn capture_find_back(&self) -> Option<FindBack> {
        let block = self.focused_block.clone()?;
        let block_text = self.blocks.iter().find(|one| one.id == block)?;
        let cell = self
            .table_edit
            .as_ref()
            .filter(|edit| edit.block == block)
            .map(|edit| (edit.row, edit.col));

        match self.table_edit.as_ref().filter(|edit| edit.block == block) {
            Some(edit) => Some(FindBack {
                block,
                anchor: edit.edit.anchor,
                focus: edit.edit.focus,
                cell,
            }),
            None => Some(FindBack {
                block: block.clone(),
                anchor: block_text.edit.anchor,
                focus: block_text.edit.focus,
                cell: None,
            }),
        }
    }

    fn restore_find_back(&mut self, back: FindBack) {
        let Some(block) = self.blocks.iter().find(|block| block.id == back.block) else {
            return;
        };

        if !block.kind.has_field() {
            return;
        }

        if let Some((row, col)) = back.cell {
            self.focus_table_cell(&back.block, row, col, Some(back.focus));

            if let Some(edit) = self.table_edit.as_mut() {
                let len = edit.edit.text.len();

                edit.edit
                    .set_selection(back.anchor.min(len), back.focus.min(len));
            }

            return;
        }

        self.focus_block(&back.block, back.focus);

        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == back.block) {
            let len = block.edit.text.len();

            block
                .edit
                .set_selection(back.anchor.min(len), back.focus.min(len));
        }
    }

    pub(crate) fn find_keys(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if event.is_command('f') {
            self.close_find();
            tx.instant();

            return true;
        }

        if event.key == Key::Escape {
            self.close_find();
            tx.instant();

            return true;
        }

        let path = tx.focused_path().unwrap_or_default();
        let in_query = path
            .split('/')
            .any(|part| part == crate::ui::find::FIELD_KEY);
        let in_replace = path
            .split('/')
            .any(|part| part == crate::ui::find::REPLACE_KEY);

        if (in_query || in_replace)
            && event.key == Key::Enter
            && !event.mods.cmd
            && !event.mods.ctrl
            && !event.mods.alt
        {
            if in_replace {
                if !self.replace_with_notice(false, tx) {
                    self.focus_find_replace = true;
                }
            } else {
                self.find_step(match event.mods.shift {
                    true => -1,
                    false => 1,
                });
                self.focus_find = true;
                tx.instant();
            }

            return true;
        }

        false
    }
}

fn gather_matches(
    out: &mut Vec<FindMatch>,
    block: &str,
    cell: Option<(usize, usize)>,
    read: &markdown::BlockRead,
    raw: &str,
    query: &str,
    fold: &rune_kit::search::Fold,
) {
    for range in fold.find(&read.shown, query) {
        let from = read.raw_at(raw, range.start);
        let to = read.raw_end(raw, range.end);

        if from < to {
            out.push(FindMatch {
                block: block.to_string(),
                from,
                to,
                cell,
                replaceable: !read.contains_hidden(from..to),
            });
        }
    }
}

fn amend_block(block: &mut LiveBlock, next: String) -> bool {
    if block.edit.text == next {
        return false;
    }

    let (anchor, focus) = (
        block.edit.anchor.min(next.len()),
        block.edit.focus.min(next.len()),
    );

    block.edit.amend_text(next);
    let len = block.edit.text.len();

    block.edit.set_selection(anchor.min(len), focus.min(len));
    true
}

#[cfg(test)]
#[path = "tests/find.rs"]
mod tests;
