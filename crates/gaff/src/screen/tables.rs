use rune::{Key, KeyEvent, Tx};

use super::*;
use crate::keys;
use crate::ui::markdown::table::{
    Table, cell_offset_to_raw, parse_layout, parse_separator, raw_offset_to_cell,
};

#[derive(Clone)]
pub struct TableEdit {
    pub block: String,
    pub row: usize,
    pub col: usize,
    pub edit: TextEdit,
}

pub fn cell_read_key(id: &str, row: usize, col: usize) -> String {
    format!("read-{id}:{row}:{col}")
}

pub fn parse_cell_read_key(key: &str) -> Option<(String, usize, usize)> {
    let rest = key.strip_prefix("read-")?;
    let mut parts = rest.split(':');
    let block = parts.next()?;
    let row = parts.next()?.parse().ok()?;
    let col = parts.next()?.parse().ok()?;

    if block.is_empty() || parts.next().is_some() {
        return None;
    }

    Some((block.to_string(), row, col))
}

fn clamped(table: &Table, row: usize, col: usize) -> (usize, usize) {
    let rows = table.rows.len().max(1);
    let cols = table.columns();

    (row.min(rows - 1), col.min(cols - 1))
}

fn cell_text(table: &Table, row: usize, col: usize) -> String {
    table
        .rows
        .get(row)
        .and_then(|row| row.get(col))
        .cloned()
        .unwrap_or_default()
}

fn looks_table_row(line: &str) -> bool {
    let line = line.trim();

    !line.is_empty() && line.contains('|')
}

// The block pieces a pasted table brings with it, or none when the text holds no table.
pub(crate) fn paste_pieces(text: &str) -> Option<Vec<(Block, String)>> {
    let lines: Vec<&str> = text.lines().collect();
    let mut pieces: Vec<(Block, String)> = Vec::new();
    let mut prose: Vec<&str> = Vec::new();
    let mut found = false;
    let mut at = 0;

    let flush = |prose: &mut Vec<&str>, pieces: &mut Vec<(Block, String)>| {
        if prose.is_empty() {
            return;
        }

        let joined = prose.join("\n");
        let trimmed = joined.trim_matches('\n');

        if !trimmed.trim().is_empty() {
            pieces.push((Block::Text, trimmed.to_string()));
        }

        prose.clear();
    };

    while at < lines.len() {
        let line = lines[at];

        if looks_table_row(line)
            && lines
                .get(at + 1)
                .is_some_and(|next| parse_separator(next).is_some())
        {
            let mut end = at + 2;

            while end < lines.len() && looks_table_row(lines[end]) {
                end += 1;
            }

            let raw = lines[at..end].join("\n");

            flush(&mut prose, &mut pieces);
            let table = Table::parse(&raw);

            pieces.push((Block::Table, table.serialize()));
            found = true;
            at = end;
            continue;
        }

        prose.push(line);
        at += 1;
    }

    flush(&mut prose, &mut pieces);

    found.then_some(pieces)
}

impl Screen {
    pub(super) fn sync_table_focus(&mut self, id: &str) {
        let table = self
            .blocks
            .iter()
            .find(|block| block.id == id)
            .is_some_and(|block| block.kind == Block::Table);

        if !table {
            self.table_edit = None;

            return;
        }

        if self
            .table_edit
            .as_ref()
            .is_some_and(|edit| edit.block == id)
        {
            self.reconcile_table_edit();

            return;
        }

        self.reload_table_edit(id, 0, 0, None);
    }

    fn reload_table_edit(&mut self, id: &str, row: usize, col: usize, caret: Option<usize>) {
        let Some(block) = self
            .blocks
            .iter()
            .find(|block| block.id == id && block.kind == Block::Table)
        else {
            self.table_edit = None;

            return;
        };
        let layout = parse_layout(&block.edit.text);
        let (row, col) = clamped(&layout.table, row, col);
        let cell = cell_text(&layout.table, row, col);
        let focused = self
            .table_edit
            .as_ref()
            .is_some_and(|edit| edit.block == id && edit.edit.focused && edit.edit.text == cell);
        let mut edit = TextEdit::new(&cell);
        let len = edit.text.len();

        edit.focused = focused || self.focused_block.as_deref() == Some(id);
        edit.set_caret(caret.unwrap_or(len).min(len));
        self.table_edit = Some(TableEdit {
            block: id.to_string(),
            row,
            col,
            edit,
        });
    }

    pub(super) fn reconcile_table_edit(&mut self) {
        let Some(edit) = self.table_edit.as_ref() else {
            return;
        };
        let id = edit.block.clone();
        let Some(block) = self
            .blocks
            .iter()
            .find(|block| block.id == id && block.kind == Block::Table)
        else {
            self.table_edit = None;

            return;
        };
        let layout = parse_layout(&block.edit.text);
        let (row, col) = clamped(&layout.table, edit.row, edit.col);
        let cell = cell_text(&layout.table, row, col);

        if let Some(edit) = self.table_edit.as_mut() {
            edit.row = row;
            edit.col = col;

            if edit.edit.text != cell {
                let anchor = edit.edit.anchor.min(cell.len());
                let focus = edit.edit.focus.min(cell.len());

                edit.edit.replace_text(cell);
                edit.edit.set_selection(anchor, focus);
            }
        }
    }

    pub fn focus_table_cell(&mut self, id: &str, row: usize, col: usize, caret: Option<usize>) {
        self.reload_table_edit(id, row, col, caret);

        if self.table_edit.is_none() {
            return;
        }

        self.title.focused = false;
        self.focused_block = Some(id.to_string());
        self.pending_focus = Some(id.to_string());

        for block in &mut self.blocks {
            if block.id != id {
                block.edit.focused = false;
            }
        }
    }

    pub fn edit_table_cell(&mut self, id: &str) {
        let Some(edit) = self.table_edit.as_ref().filter(|edit| edit.block == id) else {
            return;
        };
        let (row, col, cell) = (edit.row, edit.col, edit.edit.text.clone());
        let Some(index) = self
            .blocks
            .iter()
            .position(|block| block.id == id && block.kind == Block::Table)
        else {
            return;
        };
        let mut table = Table::parse(&self.blocks[index].edit.text);

        if table.rows.is_empty() {
            table = Table::starter();
        }

        let (row, col) = clamped(&table, row, col);
        let cols = table.columns();

        table.rows[row].resize(cols, String::new());

        if table.rows[row][col] != cell {
            table.rows[row][col] = cell;
            let next = table.serialize();

            if self.blocks[index].edit.text != next {
                self.blocks[index].edit.amend_text(next);
            }
        }
    }

    fn write_table(
        &mut self,
        id: &str,
        table: Table,
        row: usize,
        col: usize,
        caret: Option<usize>,
    ) {
        let Some(block) = self
            .blocks
            .iter_mut()
            .find(|block| block.id == id && block.kind == Block::Table)
        else {
            return;
        };
        let next = table.serialize();

        if block.edit.text != next {
            block.edit.amend_text(next);
        }

        let (row, col) = clamped(&table, row, col);
        let cell = cell_text(&table, row, col);
        let mut edit = TextEdit::new(&cell);
        let len = edit.text.len();

        edit.focused = self.focused_block.as_deref() == Some(id);
        edit.set_caret(caret.unwrap_or(len).min(len));
        self.table_edit = Some(TableEdit {
            block: id.to_string(),
            row,
            col,
            edit,
        });
        self.title.focused = false;
        self.focused_block = Some(id.to_string());
        self.pending_focus = Some(id.to_string());

        for block in &mut self.blocks {
            if block.id != id {
                block.edit.focused = false;
            }
        }
    }

    fn active_table(&self, id: &str) -> Option<Table> {
        let block = self
            .blocks
            .iter()
            .find(|block| block.id == id && block.kind == Block::Table)?;

        Some(Table::parse(&block.edit.text))
    }

    fn active_cell(&self, id: &str) -> (usize, usize) {
        self.table_edit
            .as_ref()
            .filter(|edit| edit.block == id)
            .map(|edit| (edit.row, edit.col))
            .unwrap_or((0, 0))
    }

    pub fn table_add_row(&mut self, id: &str) {
        let Some(mut table) = self.active_table(id) else {
            return;
        };
        let (row, col) = clamped(&table, self.active_cell(id).0, self.active_cell(id).1);

        table.insert_row_below(row);
        self.write_table(id, table, row + 1, col, Some(0));
    }

    pub fn table_add_column(&mut self, id: &str) {
        let Some(mut table) = self.active_table(id) else {
            return;
        };
        let (row, col) = clamped(&table, self.active_cell(id).0, self.active_cell(id).1);

        table.insert_col_after(col);
        self.write_table(id, table, row, col + 1, Some(0));
    }

    pub fn table_remove_row(&mut self, id: &str) {
        let Some(mut table) = self.active_table(id) else {
            return;
        };
        let (row, col) = clamped(&table, self.active_cell(id).0, self.active_cell(id).1);

        table.remove_row(row);
        let next = row.min(table.rows.len().saturating_sub(1));

        self.write_table(id, table, next, col, None);
    }

    pub fn table_remove_column(&mut self, id: &str) {
        let Some(mut table) = self.active_table(id) else {
            return;
        };
        let (row, col) = clamped(&table, self.active_cell(id).0, self.active_cell(id).1);

        table.remove_col(col);
        let next = col.min(table.columns().saturating_sub(1));

        self.write_table(id, table, row, next, None);
    }

    pub fn table_move(&mut self, id: &str, by: isize) {
        let Some(table) = self.active_table(id) else {
            return;
        };
        let (row, col) = clamped(&table, self.active_cell(id).0, self.active_cell(id).1);
        let cols = table.columns();
        let rows = table.rows.len().max(1);

        if by > 0 {
            if col + 1 < cols {
                self.focus_table_cell(id, row, col + 1, Some(0));
            } else if row + 1 < rows {
                self.focus_table_cell(id, row + 1, 0, Some(0));
            } else {
                let mut table = table;

                table.insert_row_below(row);
                self.write_table(id, table, row + 1, 0, Some(0));
            }
        } else if col > 0 {
            self.focus_table_cell(id, row, col - 1, None);
        } else if row > 0 {
            self.focus_table_cell(id, row - 1, cols - 1, None);
        }
    }

    fn table_vertical(&mut self, id: &str, delta: isize) -> bool {
        let Some(table) = self.active_table(id) else {
            return false;
        };
        let (row, col) = clamped(&table, self.active_cell(id).0, self.active_cell(id).1);
        let rows = table.rows.len() as isize;
        let next = row as isize + delta;

        if next < 0 || next >= rows {
            return false;
        }

        let caret = self.table_edit.as_ref().map(|edit| edit.edit.focus);

        self.focus_table_cell(id, next as usize, col, caret);

        true
    }

    pub fn add_text_below_table(&mut self, id: &str) -> bool {
        let Some(index) = self
            .blocks
            .iter()
            .position(|block| block.id == id && block.kind == Block::Table)
        else {
            return false;
        };

        if index + 1 != self.blocks.len() {
            return false;
        }

        let fresh = self.fresh_block();
        let fresh_id = fresh.id.clone();

        self.blocks.push(fresh);
        self.focus_block(&fresh_id, 0);

        true
    }

    pub fn press_under_table(&mut self, tx: &mut Tx) {
        if !self.restored_marks().is_empty() {
            self.clear_selection();
        }

        let Some(last) = self
            .blocks
            .last()
            .filter(|block| block.kind == Block::Table)
        else {
            return;
        };
        let id = last.id.clone();
        let Some(point) = tx.press_point() else {
            return;
        };

        tx.read_layout(format!("table-{id}"), move |s: &mut Screen, rect, tx| {
            let Some(rect) = rect else {
                return;
            };

            if point.window_y <= rect[1] + rect[3] {
                return;
            }

            s.clear_selection();

            if s.add_text_below_table(&id) {
                tx.instant();
            }
        });
    }

    pub fn table_enter(&mut self, id: &str) {
        let Some(table) = self.active_table(id) else {
            return;
        };
        let (row, col) = clamped(&table, self.active_cell(id).0, self.active_cell(id).1);

        if row + 1 < table.rows.len() {
            self.focus_table_cell(id, row + 1, col, Some(0));
        } else {
            let mut table = table;

            table.insert_row_below(row);
            self.write_table(id, table, row + 1, col, Some(0));
        }
    }

    pub(super) fn table_block_range(
        &self,
        id: &str,
        row: usize,
        col: usize,
        from: usize,
        to: usize,
    ) -> Option<(usize, usize)> {
        let block = self
            .blocks
            .iter()
            .find(|block| block.id == id && block.kind == Block::Table)?;
        let layout = parse_layout(&block.edit.text);
        let range = layout.cell_range(row, col)?;
        let cell = layout.table.rows.get(row)?.get(col)?;
        let from = cell_offset_to_raw(cell, from).min(range.end - range.start);
        let to = cell_offset_to_raw(cell, to).min(range.end - range.start);

        Some((range.start + from, range.start + to))
    }

    pub(super) fn select_table_raw(&mut self, id: &str, from: usize, to: usize) -> bool {
        let Some(block) = self
            .blocks
            .iter()
            .find(|block| block.id == id && block.kind == Block::Table)
        else {
            return false;
        };
        let layout = parse_layout(&block.edit.text);
        let mut found = None;

        for (row, cells) in layout.table.rows.iter().enumerate() {
            for col in 0..cells.len() {
                if let Some(range) = layout.cell_range(row, col)
                    && from >= range.start
                    && to <= range.end
                {
                    found = Some((row, col));
                    break;
                }
            }

            if found.is_some() {
                break;
            }
        }

        let Some((row, col)) = found else {
            return false;
        };
        let Some(range) = layout.cell_range(row, col) else {
            return false;
        };
        let Some(cell) = layout.table.rows.get(row).and_then(|cells| cells.get(col)) else {
            return false;
        };
        let a = raw_offset_to_cell(cell, from - range.start);
        let b = raw_offset_to_cell(cell, to - range.start);

        self.focus_table_cell(id, row, col, Some(b));

        if let Some(edit) = self.table_edit.as_mut() {
            let len = edit.edit.text.len();

            edit.edit.set_selection(a.min(len), b.min(len));
        }

        true
    }

    pub fn table_key(&mut self, id: &str, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.table_edit.as_ref().is_none_or(|edit| edit.block != id) {
            return false;
        }

        if keys::undo(event) {
            if self.undo_document(tx) {
                tx.instant();
            }

            return true;
        }

        if keys::redo(event) {
            if self.redo_document(tx) {
                tx.instant();
            }

            return true;
        }

        if event.is_command('a') {
            let whole = self.table_edit.as_ref().is_some_and(|edit| {
                let len = edit.edit.text.len();
                let (a, b) = (
                    edit.edit.anchor.min(edit.edit.focus),
                    edit.edit.anchor.max(edit.edit.focus),
                );

                a == 0 && b == len
            });

            if whole {
                tx.select_all_text("blocks");

                return true;
            }

            return false;
        }

        match event.key {
            Key::Tab if !event.mods.cmd && !event.mods.ctrl && !event.mods.alt => {
                self.table_move(
                    id,
                    match event.mods.shift {
                        true => -1,
                        false => 1,
                    },
                );
                tx.instant();

                true
            }
            Key::Enter => {
                self.table_enter(id);
                tx.instant();

                true
            }
            Key::Up => {
                if self.table_vertical(id, -1) {
                    tx.instant();

                    return true;
                }

                let moved = self.move_focus(id, -1);
                if moved {
                    self.finish_focus_move(tx);
                }

                moved
            }
            Key::Down => {
                if self.table_vertical(id, 1) {
                    tx.instant();

                    return true;
                }

                let moved = self.move_focus(id, 1);

                if moved {
                    self.finish_focus_move(tx);

                    return true;
                }

                let added = self.add_text_below_table(id);

                if added {
                    tx.instant();
                }

                added
            }
            _ => false,
        }
    }

    // Whether a selection covers every word cell of a table block.
    pub(super) fn table_covers_all(text: &str, ranges: &[(usize, usize)]) -> bool {
        let layout = parse_layout(text);
        let mut nonempty = false;

        for (row, cells) in layout.table.rows.iter().enumerate() {
            for col in 0..cells.len() {
                let Some(range) = layout.cell_range(row, col) else {
                    continue;
                };

                if range.start >= range.end {
                    continue;
                }

                nonempty = true;

                if !ranges
                    .iter()
                    .any(|(from, to)| *from <= range.start && *to >= range.end)
                {
                    return false;
                }
            }
        }

        nonempty
    }

    pub(super) fn table_piece_selection(
        &self,
        piece: &Chosen,
    ) -> Option<(String, std::ops::Range<usize>)> {
        let block = self
            .blocks
            .iter()
            .find(|block| block.id == piece.block && block.kind == Block::Table)?;
        let layout = parse_layout(&block.edit.text);

        for (row, cells) in layout.table.rows.iter().enumerate() {
            for (col, cell) in cells.iter().enumerate() {
                let Some(range) = layout.cell_range(row, col) else {
                    continue;
                };

                if piece.from < piece.to && piece.from >= range.start && piece.to <= range.end {
                    let a = raw_offset_to_cell(cell, piece.from - range.start);
                    let b = raw_offset_to_cell(cell, piece.to - range.start);
                    let read = markdown::block_read(Block::Text, cell, &crate::theme::kit(true));
                    let shown = read.shown_range(a.min(cell.len())..b.min(cell.len()));

                    return Some((cell_read_key(&block.id, row, col), shown));
                }
            }
        }

        None
    }

    pub fn paste_table(&mut self, id: &str, text: &str) -> bool {
        let Some(index) = self
            .blocks
            .iter()
            .position(|block| block.id == id && block.kind == Block::Text)
        else {
            return false;
        };
        let Some(pieces) = paste_pieces(text) else {
            return false;
        };
        let block = &self.blocks[index];
        let len = block.edit.text.len();
        let (a, b) = (
            block.edit.anchor.min(block.edit.focus).min(len),
            block.edit.anchor.max(block.edit.focus).min(len),
        );
        let before = block.edit.text[..a].trim_end().to_string();
        let after = block.edit.text[b..].trim_start().to_string();
        let mut specs: Vec<(Block, String)> = Vec::new();

        if !before.trim().is_empty() {
            specs.push((Block::Text, before));
        }

        specs.extend(pieces);

        if !after.trim().is_empty() {
            specs.push((Block::Text, after));
        }

        let old_id = self.blocks[index].id.clone();
        let mut replacement = Vec::with_capacity(specs.len());
        let mut first = true;

        for (kind, text) in specs {
            let block_id = match first {
                true => old_id.clone(),
                false => self.new_block_id(),
            };

            first = false;
            let mut edit = TextEdit::new(&text);
            let len = edit.text.len();

            edit.set_caret(len);
            replacement.push(LiveBlock {
                id: block_id,
                kind,
                raw_kind: None,
                depth: 0,
                code_language: None,
                title: None,
                edit,
                region: None,
                owner: None,
                alt: None,
                width: None,
            });
        }

        self.blocks.splice(index..=index, replacement);

        if let Some((_table_at, table_id)) = self
            .blocks
            .iter()
            .enumerate()
            .skip(index)
            .find(|(_, block)| block.kind == Block::Table)
            .map(|(at, block)| (at, block.id.clone()))
        {
            self.focus_table_cell(&table_id, 0, 0, Some(0));
        }

        self.chosen.clear();
        self.menu_closed = true;
        self.menu_ready = false;
        self.menu_spot.set(None);

        true
    }
}

#[cfg(test)]
mod tests;
