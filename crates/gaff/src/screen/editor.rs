use super::*;

impl Screen {
    pub(super) fn fresh_block(&mut self) -> LiveBlock {
        LiveBlock {
            id: self.new_block_id(),
            kind: Block::Text,
            raw_kind: None,
            depth: 0,
            code_language: None,
            title: None,
            edit: TextEdit::default(),
            region: None,
            owner: None,
            alt: None,
            width: None,
        }
    }

    pub(super) fn new_block_id(&mut self) -> String {
        self.next_block += 1;

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |span| span.as_nanos());

        format!("b{nanos:x}-{}", self.next_block)
    }

    // Opens a new text line under a divider, or finds the first block that draws a field and
    // adds one when none does.
    pub(super) fn focus_under_divider(&mut self, index: usize) {
        let fresh = self.fresh_block();
        let id = fresh.id.clone();

        self.blocks.insert(index + 1, fresh);
        self.focus_block(&id, 0);
    }

    pub fn first_field_id(&mut self) -> String {
        if let Some(id) = self
            .blocks
            .iter()
            .find(|block| block.kind.has_field())
            .map(|block| block.id.clone())
        {
            return id;
        }

        let fresh = self.fresh_block();
        let id = fresh.id.clone();

        self.blocks.push(fresh);
        id
    }

    pub fn focus_first_field(&mut self) {
        let id = self.first_field_id();

        self.focus_block(&id, 0);
    }

    pub fn focused(&self) -> Option<&LiveBlock> {
        let id = self.focused_block.as_ref()?;

        self.blocks
            .iter()
            .find(|block| &block.id == id)
            .or_else(|| self.blocks.first())
    }

    pub(super) fn focused_mut(&mut self) -> Option<&mut LiveBlock> {
        let id = self.focused_block.clone()?;
        let at = self
            .blocks
            .iter()
            .position(|block| block.id == id)
            .unwrap_or(0);

        self.blocks.get_mut(at)
    }

    pub fn edit_mut(&mut self, id: &str) -> &mut TextEdit {
        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
        }

        let at = self
            .blocks
            .iter()
            .position(|block| block.id == id)
            .unwrap_or(0);

        &mut self.blocks[at].edit
    }

    pub fn block_key(id: &str) -> String {
        format!("block-{id}")
    }

    pub fn table_field_key(id: &str) -> String {
        format!("table-field-{id}")
    }

    pub fn focus_key(&self, id: &str) -> String {
        let table = self
            .blocks
            .iter()
            .any(|block| block.id == id && block.kind == Block::Table);

        match table {
            true => Self::table_field_key(id),
            false => Self::block_key(id),
        }
    }

    pub fn block_of_key(key: &str) -> Option<&str> {
        key.strip_prefix("table-field-")
            .or_else(|| key.strip_prefix("block-"))
    }

    pub fn focused_key(&self) -> Option<String> {
        self.focused().map(|block| match block.kind {
            Block::Table => Self::table_field_key(&block.id),
            _ => Self::block_key(&block.id),
        })
    }

    /// Keeps only this block's focus flag, so no earlier field takes the keyboard back.
    pub fn only_block_focus(&mut self, id: &str) {
        for block in &mut self.blocks {
            if block.id != id {
                block.edit.focused = false;
            }
        }

        self.sync_table_focus(id);
    }

    /// Puts the keyboard in one block at a byte offset.
    pub fn edit_block_at(&mut self, id: &str, at: usize) {
        self.focus_block(id, at);
    }

    /// Puts the keyboard in one block, at one caret place in it.
    pub fn focus_block(&mut self, id: &str, caret: usize) {
        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) {
            block.edit.set_caret(caret.min(block.edit.text.len()));
        }

        self.title.focused = false;
        self.focused_block = Some(id.to_string());
        self.pending_focus = Some(id.to_string());
        self.sync_table_focus(id);
    }

    pub fn in_code_block(&self) -> bool {
        self.focused()
            .is_some_and(|block| block.kind == Block::Code)
    }

    // The blocks the selection covers, else the focused block.
    pub(super) fn selected_blocks(&self) -> Vec<String> {
        if !self.chosen.is_empty() {
            let first = self
                .blocks
                .iter()
                .position(|block| self.chosen.iter().any(|piece| piece.block == block.id));
            let last = self
                .blocks
                .iter()
                .rposition(|block| self.chosen.iter().any(|piece| piece.block == block.id));

            if let (Some(first), Some(last)) = (first, last) {
                return self.blocks[first..=last]
                    .iter()
                    .map(|block| block.id.clone())
                    .collect();
            }

            let mut ids = Vec::new();

            for piece in &self.chosen {
                if !ids.contains(&piece.block) {
                    ids.push(piece.block.clone());
                }
            }

            return ids;
        }

        self.focused_block.iter().cloned().collect()
    }

    /// The kind every selected block has, or none when the selection takes in more than one kind.
    pub fn selection_kind(&self) -> Option<Block> {
        let mut kinds = self.selected_blocks().into_iter().filter_map(|id| {
            self.blocks
                .iter()
                .find(|block| block.id == id)
                .map(|block| block.kind.menu_kind())
        });
        let first = kinds.next()?;

        kinds.all(|kind| kind == first).then_some(first)
    }

    /// The kind of the first block the selection touches.
    pub fn selection_lead(&self) -> Block {
        self.selected_blocks()
            .first()
            .and_then(|id| self.blocks.iter().find(|block| &block.id == id))
            .map_or(Block::Text, |block| block.kind)
    }

    /// Replaces a cross-block selection with `insert`, leaving the caret at the join.
    pub fn replace_selection(&mut self, insert: &str, tx: &mut rune::Tx) -> bool {
        if self.chosen.is_empty() {
            return false;
        }

        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();
        let chosen = std::mem::take(&mut self.chosen);
        let kit = crate::theme::kit(true);
        let mut by_block: Vec<(String, Vec<(usize, usize)>)> = Vec::new();

        for piece in chosen {
            if let Some((_, ranges)) = by_block.iter_mut().find(|(id, _)| *id == piece.block) {
                ranges.push((piece.from, piece.to));
            } else {
                by_block.push((piece.block, vec![(piece.from, piece.to)]));
            }
        }

        let Some(first_index) = self
            .blocks
            .iter()
            .position(|block| by_block.iter().any(|(id, _)| *id == block.id))
        else {
            tx.clear_text_selection();

            return false;
        };
        let last_index = self
            .blocks
            .iter()
            .rposition(|block| by_block.iter().any(|(id, _)| *id == block.id))
            .unwrap_or(first_index);

        let first_id = self.blocks[first_index].id.clone();
        let mut next_blocks = Vec::with_capacity(self.blocks.len());
        let mut first_kept = false;
        let mut caret = 0;
        let mut before_first: Option<String> = None;
        let mut after_first: Option<(String, usize)> = None;

        for (index, mut block) in self.blocks.drain(..).enumerate() {
            let Some((_, ranges)) = by_block.iter().find(|(id, _)| *id == block.id) else {
                if index > first_index && index < last_index && block.edit.text.trim().is_empty() {
                    continue;
                }

                if index < first_index {
                    before_first = Some(block.id.clone());
                } else if after_first.is_none() {
                    let read = markdown::block_read(block.kind, &block.edit.text, &kit);
                    let at = read.raw_at(&block.edit.text, 0);

                    after_first = Some((block.id.clone(), at));
                }

                next_blocks.push(block);
                continue;
            };

            let text = block.edit.text.clone();
            let len = text.len();
            let mut ranges: Vec<(usize, usize)> = ranges
                .iter()
                .map(|(from, to)| ((*from).min(len), (*to).min(len)))
                .filter(|(from, to)| from < to)
                .collect();

            ranges.sort_by_key(|(from, _)| *from);
            let mut merged: Vec<(usize, usize)> = Vec::new();

            for (from, to) in ranges {
                match merged.last_mut() {
                    Some(last) if from <= last.1 => last.1 = last.1.max(to),
                    _ => merged.push((from, to)),
                }
            }

            if merged.is_empty() {
                if index < first_index {
                    before_first = Some(block.id.clone());
                } else if index > first_index && after_first.is_none() {
                    let read = markdown::block_read(block.kind, &block.edit.text, &kit);
                    let at = read.raw_at(&block.edit.text, 0);

                    after_first = Some((block.id.clone(), at));
                }

                next_blocks.push(block);
                continue;
            }

            let read = markdown::block_read(block.kind, &text, &kit);
            let whole_from = read.raw_at(&text, 0);
            let whole_to = read.raw_end(&text, read.shown.len());
            let covers_all = match block.kind {
                Block::Table => Screen::table_covers_all(&text, &merged),
                _ => {
                    whole_from < whole_to
                        && merged.first().is_some_and(|(from, _)| *from <= whole_from)
                        && merged.last().is_some_and(|(_, to)| *to >= whole_to)
                }
            };
            let is_first = index == first_index;

            if is_first && !insert.is_empty() {
                let at = merged.first().map_or(0, |(from, _)| *from);
                let (next, at) = match covers_all {
                    true => {
                        if block.kind == Block::Table {
                            block.set_kind(Block::Text);
                            block.depth = 0;
                        }

                        (insert.to_string(), insert.len())
                    }
                    false => {
                        let mut next = text;

                        for (from, to) in merged.iter().rev() {
                            next.replace_range(*from..*to, "");
                        }

                        let at = at.min(next.len());

                        next.insert_str(at, insert);
                        (next, at + insert.len())
                    }
                };

                block.edit.amend_text(next);
                block.edit.set_selection(at, at);
                caret = at;
                first_kept = true;
                next_blocks.push(block);
                continue;
            }

            if covers_all {
                continue;
            }

            let mut next = text;

            for (from, to) in merged.iter().rev() {
                next.replace_range(*from..*to, "");
            }

            let at = merged.first().map_or(0, |(from, _)| *from);

            if is_first {
                block.edit.amend_text(next);
                block.edit.set_selection(at, at);
                caret = at;
                first_kept = true;
                next_blocks.push(block);
                continue;
            }

            // Words left after a mid-block selection join the kept first block.
            if first_kept {
                if let Some(kept) = next_blocks.iter_mut().find(|block| block.id == first_id) {
                    let mut joined = kept.edit.text.clone();

                    joined.push_str(&next);
                    kept.edit.amend_text(joined);
                    kept.edit.set_selection(caret, caret);
                }

                continue;
            }

            block.edit.amend_text(next);
            let at = at.min(block.edit.text.len());

            block.edit.set_caret(at);

            if index > first_index && after_first.is_none() {
                after_first = Some((block.id.clone(), at));
            }

            next_blocks.push(block);
        }

        self.blocks = next_blocks;
        self.reconcile_table_edit();

        let target = match first_kept {
            true => Some((first_id, caret)),
            false => match after_first {
                Some((id, at)) => Some((id, at)),
                None => before_first.map(|id| {
                    let len = self
                        .blocks
                        .iter()
                        .find(|block| block.id == id)
                        .map_or(0, |block| block.edit.text.len());

                    (id, len)
                }),
            },
        };

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
        }

        let (id, at) = match target {
            Some((id, at)) if self.blocks.iter().any(|block| block.id == id) => (id, at),
            _ => {
                let block = &self.blocks[0];

                (block.id.clone(), block.edit.text.len())
            }
        };

        self.focus_block(&id, at);
        self.only_block_focus(&id);
        self.menu_closed = true;
        self.menu_ready = false;
        self.menu_spot.set(None);
        self.menu_seen = self.selection_signature();
        tx.clear_text_selection();
        self.pending_typing =
            (!insert.is_empty()).then(|| (id.clone(), insert.chars().any(char::is_whitespace)));

        true
    }

    /// The focused block when it holds a block and no words yet: the block a placeholder names.
    pub fn empty_block(&self) -> Option<Block> {
        let block = self.focused()?;

        if block.edit.anchor != block.edit.focus {
            return None;
        }

        match block.kind {
            Block::Text | Block::Table | Block::Image | Block::Video => None,
            _ => block.edit.text.trim().is_empty().then_some(block.kind),
        }
    }

    /// Drops an empty block to text. Answers whether the key was consumed.
    pub fn drop_empty_block(&mut self) -> bool {
        if self.empty_block().is_none() {
            return false;
        }

        if let Some(block) = self.focused_mut() {
            block.set_kind(Block::Text);
            block.depth = 0;
            block.edit.amend_text(String::new());
            block.edit.set_caret(0);
        }

        true
    }

    /// Splits the focused block at the caret; list items continue their list.
    pub fn split_block(&mut self, id: &str) {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return;
        };
        let block = &self.blocks[index];
        let a = block.edit.anchor.min(block.edit.focus);
        let b = block.edit.anchor.max(block.edit.focus);
        let kind = block.kind;
        let right_kind = match kind {
            Block::Bullet => Block::Bullet,
            Block::Numbered => Block::Numbered,
            Block::Task(_) => Block::Task(false),
            _ => Block::Text,
        };
        let depth = block.depth;

        // A heading or quote stays whole when Enter lands at its head, with a text line put above.
        if a == 0 && b == 0 && matches!(kind, Block::Heading(_) | Block::Quote) {
            let fresh = self.fresh_block();

            self.blocks.insert(index, fresh);
            self.focus_block(id, 0);

            return;
        }
        let text = self.blocks[index].edit.text.clone();
        let left = text[..a].to_string();
        let right = text[b..].to_string();

        self.blocks[index].edit.amend_text(left.clone());
        self.blocks[index].edit.set_caret(left.len());

        let new_id = self.new_block_id();
        let mut edit = TextEdit::new(&right);

        edit.set_caret(0);
        self.blocks.insert(
            index + 1,
            LiveBlock {
                id: new_id.clone(),
                kind: right_kind,
                raw_kind: None,
                depth,
                code_language: None,
                title: None,
                edit,
                region: None,
                owner: None,
                alt: None,
                width: None,
            },
        );
        self.focused_block = Some(new_id.clone());
        self.pending_focus = Some(new_id);
    }

    /// Joins a block at its start to the one above, or steps up into a kind that cannot join.
    pub fn backspace_at_start(&mut self, id: &str) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };

        if index == 0 {
            return false;
        }

        let block = &self.blocks[index];

        if block.edit.anchor != block.edit.focus || block.edit.focus != 0 {
            return false;
        }

        let previous = &self.blocks[index - 1];

        match previous.kind {
            Block::Table => {
                let table = markdown::Table::parse(&previous.edit.text);
                let row = table.rows.len().saturating_sub(1);
                let col = table.columns().saturating_sub(1);
                let previous_id = previous.id.clone();
                let caret = table
                    .rows
                    .get(row)
                    .and_then(|row| row.get(col))
                    .map_or(0, String::len);

                if self.blocks[index].edit.text.trim().is_empty() {
                    self.blocks.remove(index);
                }

                self.focus_table_cell(&previous_id, row, col, Some(caret));

                true
            }
            Block::Divider => {
                self.blocks.remove(index - 1);
                self.focus_block(id, 0);

                true
            }
            Block::Code | Block::Image | Block::Video => {
                let end = previous.edit.text.len();
                let previous_id = previous.id.clone();

                if self.blocks[index].edit.text.trim().is_empty() {
                    self.blocks.remove(index);
                }

                self.focus_block(&previous_id, end);

                true
            }
            _ => {
                let joined_at = self.blocks[index - 1].edit.text.len();
                let tail = self.blocks[index].edit.text.clone();
                let mut head = self.blocks[index - 1].edit.text.clone();

                head.push_str(&tail);
                self.blocks[index - 1].edit.amend_text(head);
                self.blocks.remove(index);

                let previous_id = self.blocks[index - 1].id.clone();

                self.focus_block(&previous_id, joined_at);

                true
            }
        }
    }

    /// Whether the caret stands on the first line of its block.
    pub fn caret_first_line(&self, id: &str) -> bool {
        self.blocks
            .iter()
            .find(|block| block.id == id)
            .is_some_and(|block| {
                !block.edit.text[..block.edit.focus.min(block.edit.text.len())].contains('\n')
            })
    }

    /// Whether the caret stands on the last line of its block.
    pub fn caret_last_line(&self, id: &str) -> bool {
        self.blocks
            .iter()
            .find(|block| block.id == id)
            .is_some_and(|block| {
                !block.edit.text[block.edit.focus.min(block.edit.text.len())..].contains('\n')
            })
    }

    /// Moves the caret to the block above or below, keeping the column it stood in.
    pub fn move_focus(&mut self, id: &str, by: isize) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };
        let target = match by < 0 {
            true => self.blocks[..index]
                .iter()
                .rposition(|block| block.kind.has_field() || block.kind == Block::Image),
            false => self.blocks[index + 1..]
                .iter()
                .position(|block| block.kind.has_field() || block.kind == Block::Image)
                .map(|offset| index + 1 + offset),
        };
        let Some(target) = target else {
            return false;
        };

        if self.blocks[target].kind == Block::Image {
            let target_id = self.blocks[target].id.clone();
            self.clear_selection();
            self.selected_photo = Some(target_id);
            self.focused_block = None;
            self.pending_focus = None;
            self.table_edit = None;

            return true;
        }

        let column = {
            let text = &self.blocks[index].edit.text;
            let at = self.blocks[index].edit.focus.min(text.len());
            let start = text[..at].rfind('\n').map_or(0, |found| found + 1);

            at - start
        };
        let (line_start, line_end) = {
            let text = &self.blocks[target].edit.text;

            match by {
                -1 => {
                    let start = text.rfind('\n').map_or(0, |found| found + 1);

                    (start, text.len())
                }
                _ => {
                    let end = text.find('\n').unwrap_or(text.len());

                    (0, end)
                }
            }
        };
        let caret = (line_start + column).min(line_end);
        let target_id = self.blocks[target].id.clone();

        self.focus_block(&target_id, caret);

        true
    }

    // The title takes a name the row came back with, unless the person is typing in it.
    pub(crate) fn follow_title(&mut self) {
        let held = self
            .open
            .clone()
            .and_then(|id| self.name_of(&Row::Document(id)));

        if let Some(name) = held
            && self.title.text == self.title_name
            && name != self.title_name
        {
            // A name that lands while the field holds the keyboard keeps it, all taken.
            let typing = self.title.focused;

            self.title = TextEdit::new(&name);
            self.title.focused = typing;
            self.title_name = name;
            self.title_sent = None;

            if typing {
                let len = self.title.text.len();

                self.title.set_selection(0, len);
            }
        }
    }

    /// Saves the title's name when the keyboard leaves the field or on Enter.
    pub fn commit_title(&mut self) {
        let Some(id) = self.open.clone() else {
            return;
        };

        if self.title.text.trim().is_empty() {
            // A document always has a name, so an emptied title goes back to the one it had.
            self.title = TextEdit::new(&self.title_name);

            return;
        }

        let name = self.title.text.trim().to_string();

        if name == self.title_name || self.title_sent.as_deref() == Some(name.as_str()) {
            return;
        }

        if self.base.is_none() {
            return;
        }

        self.send_title_rename(id, name);
    }

    pub(super) fn send_title_rename(&mut self, id: DocumentId, name: String) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let screen = self.handle();
        let typed = name.clone();
        let retry = Retry::TitleRename(id.clone(), name.clone());

        self.title_sent = Some(name.clone());

        sync::runtime().spawn(async move {
            let result =
                sync::ask(async move { http::documents::rename(&base, &id, &typed).await }).await;

            screen.update_if(move |s, _| {
                // A slower answer for a name the person already changed again is dropped.
                if s.title_sent.as_deref() != Some(name.as_str()) {
                    return false;
                }

                match result {
                    Ok(_) => {
                        s.title_name = name;
                        s.title_sent = None;
                        s.fresh = None;
                        s.dismiss_notice(&retry);
                        s.refresh();
                    }
                    Err(error) => {
                        s.title_sent = None;
                        s.fail_request(retry, error);
                    }
                }

                true
            });
        });
    }

    /// Escape in the title takes back a document that was never named.
    pub fn cancel_title(&mut self) {
        let Some(id) = self.open.clone() else {
            return;
        };
        let row = Row::Document(id.clone());

        if self.title.text.trim() != self.title_name
            || self.fresh.take().filter(|fresh| *fresh == row).is_none()
        {
            return;
        }

        self.delete_document(id);
    }
}
