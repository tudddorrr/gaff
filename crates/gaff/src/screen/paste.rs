use super::*;

impl Screen {
    /// Puts pasted words in the body: plain words replace the selection, and lines that name a
    /// block become blocks.
    pub fn paste_blocks(&mut self, text: &str, tx: &mut rune::Tx) -> bool {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let pasted = markdown::pasted_blocks(&text);

        if pasted.is_empty() {
            return !text.is_empty()
                && !self.chosen.is_empty()
                && self.replace_selection(&text, tx);
        }

        let plain = pasted.len() == 1 && pasted[0].kind == Block::Text;

        if self.chosen.is_empty() {
            // A field takes plain words itself, so its caret and its marks stay as they are.
            return !plain && self.paste_into_block(&pasted, &text);
        }

        if plain {
            return self.replace_selection(&text, tx);
        }

        self.replace_selection("", tx) && self.paste_into_block(&pasted, &text)
    }

    // Puts the pasted blocks at the caret of the focused block, splitting that block around them.
    fn paste_into_block(&mut self, pasted: &[markdown::PastedBlock], text: &str) -> bool {
        let Some(id) = self.focused_block.clone() else {
            return false;
        };
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };
        let kind = self.blocks[index].kind;

        if kind == Block::Code {
            insert_plain(&mut self.blocks[index], text);
            self.menu_seen = self.selection_signature();

            return true;
        }

        let old_id = self.blocks[index].id.clone();
        let (before, after, from) = match kind {
            // A table holds its own markdown, so the pasted blocks land under it.
            Block::Table => (String::new(), String::new(), index + 1),
            _ => {
                let block = &self.blocks[index];
                let len = block.edit.text.len();
                let (a, b) = (
                    block.edit.anchor.min(block.edit.focus).min(len),
                    block.edit.anchor.max(block.edit.focus).min(len),
                );

                (
                    block.edit.text[..a].trim_end().to_string(),
                    block.edit.text[b..].trim_start().to_string(),
                    index,
                )
            }
        };
        let depth = match kind.is_list() {
            true => self.blocks[index].depth,
            false => 0,
        };
        let tail_kind = match kind {
            Block::Bullet => Block::Bullet,
            Block::Numbered => Block::Numbered,
            Block::Task(_) => Block::Task(false),
            _ => Block::Text,
        };
        let before_spec = (!before.is_empty()).then(|| markdown::PastedBlock {
            depth,
            ..markdown::PastedBlock::plain(kind, before)
        });
        let after_spec = (!after.is_empty()).then(|| markdown::PastedBlock {
            depth,
            ..markdown::PastedBlock::plain(tail_kind, after)
        });
        let replaces = from == index;
        let start = usize::from(before_spec.is_some());
        let pasted_end = start + pasted.len();
        let mut specs: Vec<markdown::PastedBlock> = Vec::with_capacity(pasted_end + 1);

        specs.extend(before_spec);
        specs.extend(pasted.iter().cloned());
        specs.extend(after_spec);

        let mut replacement: Vec<LiveBlock> = Vec::with_capacity(specs.len());
        let mut caret: Option<(String, usize)> = None;
        let mut after_id: Option<String> = None;
        let mut table: Option<String> = None;

        for (at, spec) in specs.into_iter().enumerate() {
            let block_id = match replaces && at == 0 {
                true => old_id.clone(),
                false => self.new_block_id(),
            };
            let mut edit = TextEdit::new(&spec.text);
            let end = edit.text.len();

            edit.set_caret(end);

            if spec.kind == Block::Table && table.is_none() {
                table = Some(block_id.clone());
            }

            if (start..pasted_end).contains(&at) && spec.kind.has_field() {
                caret = Some((block_id.clone(), end));
            }

            if at == pasted_end {
                after_id = Some(block_id.clone());
            }

            replacement.push(LiveBlock {
                id: block_id,
                kind: spec.kind,
                raw_kind: None,
                depth: spec.depth,
                code_language: spec.code_language,
                title: spec.title,
                edit,
                region: None,
                owner: None,
                alt: spec.alt,
                width: None,
            });
        }

        let count = replacement.len();
        let until = match replaces {
            true => index + 1,
            false => from,
        };

        self.blocks.splice(from..until, replacement);

        if let Some(table_id) = table {
            self.focus_table_cell(&table_id, 0, 0, Some(0));
        } else if let Some((id, at)) = caret.or_else(|| after_id.map(|id| (id, 0))) {
            self.focus_block(&id, at);
            self.only_block_focus(&id);
        } else {
            self.focus_under_divider(from + count - 1);
        }

        self.chosen.clear();
        self.menu_closed = true;
        self.menu_ready = false;
        self.menu_spot.set(None);
        self.menu_seen = self.selection_signature();

        true
    }

    /// Wraps the focused block's selected words in a link to a pasted address.
    pub fn paste_link_block(&mut self, id: &str, text: &str) -> bool {
        let Some(url) = pasted_link(text) else {
            return false;
        };
        let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) else {
            return false;
        };

        if matches!(
            block.kind,
            Block::Code | Block::Table | Block::Image | Block::Video | Block::Divider
        ) {
            return false;
        }

        if !wrap_edit_selection(&mut block.edit, url) {
            return false;
        }

        self.menu_seen = self.selection_signature();

        true
    }

    /// Wraps the focused table cell's selected words in a link to a pasted address.
    pub fn paste_link_cell(&mut self, id: &str, text: &str) -> bool {
        let Some(url) = pasted_link(text) else {
            return false;
        };
        let wrapped = match self.table_edit.as_mut() {
            Some(edit) if edit.block == id => wrap_edit_selection(&mut edit.edit, url),
            _ => false,
        };

        if !wrapped {
            return false;
        }

        self.edit_table_cell(id);
        self.menu_seen = self.selection_signature();

        true
    }

    /// Wraps a cross-block selection in links to a pasted address, one link per block.
    pub fn paste_link_selection(&mut self, text: &str) -> bool {
        let Some(url) = pasted_link(text) else {
            return false;
        };

        if self.chosen.is_empty() {
            return false;
        }

        let original = self.chosen.clone();
        let mut ranges: Vec<(usize, usize)> = original
            .iter()
            .map(|piece| (piece.from, piece.to))
            .collect();
        let mut ids: Vec<String> = Vec::new();

        for piece in &original {
            if !ids.contains(&piece.block) {
                ids.push(piece.block.clone());
            }
        }

        let mut wrapped = false;

        for id in ids {
            let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
                continue;
            };
            let skip = matches!(self.blocks[index].kind, Block::Code | Block::Divider)
                || self.block_locked(index);

            if skip {
                continue;
            }

            let mut pieces: Vec<usize> = original
                .iter()
                .enumerate()
                .filter(|(_, piece)| piece.block == id)
                .map(|(at, _)| at)
                .collect();
            pieces.sort_by_key(|&at| std::cmp::Reverse(ranges[at].0));
            let mut current = self.blocks[index].edit.text.clone();
            let mut changed = false;

            for at in pieces {
                let (from, to) = ranges[at];
                let Some((next, new_from, new_to)) = wrap_link_selection(&current, from, to, url)
                else {
                    continue;
                };

                current = next;
                ranges[at] = (new_from, new_to);
                changed = true;
            }

            if changed {
                self.blocks[index].edit.amend_text(current);
                wrapped = true;
            }
        }

        if !wrapped {
            return false;
        }

        self.chosen = original
            .into_iter()
            .zip(ranges)
            .map(|(piece, (from, to))| Chosen {
                block: piece.block,
                from,
                to,
            })
            .collect();
        self.refresh_restored_marks();
        self.reconcile_table_edit();
        self.menu_seen = self.selection_signature();

        true
    }
}

// Puts words at the selection inside one block, keeping the block's kind and its lines.
fn insert_plain(block: &mut LiveBlock, text: &str) {
    let len = block.edit.text.len();
    let (a, b) = (
        block.edit.anchor.min(block.edit.focus).min(len),
        block.edit.anchor.max(block.edit.focus).min(len),
    );
    let mut next = block.edit.text.clone();

    next.replace_range(a..b, text);
    let at = a + text.len();

    block.edit.amend_text(next);
    block.edit.set_selection(at, at);
}

// A single trimmed http or https address with no whitespace in it.
fn pasted_link(text: &str) -> Option<&str> {
    let text = text.trim();

    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }

    let lower = text.to_ascii_lowercase();

    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return None;
    }

    Some(text)
}

// The link around the words at `a..b` when they already sit inside one, with its label.
fn enclosed_link(text: &str, a: usize, b: usize) -> Option<(usize, usize, String)> {
    let mut search = 0;

    while let Some(rel) = text[search..].find('[') {
        let open = search + rel;
        let Some(close_rel) = text[open + 1..].find("](") else {
            break;
        };
        let label_end = open + 1 + close_rel;
        let url_start = label_end + 2;
        let Some(end_rel) = text[url_start..].find(')') else {
            search = open + 1;

            continue;
        };
        let end = url_start + end_rel + 1;

        if a >= open && b <= end {
            let label = &text[open + 1..label_end];

            if !label.is_empty() {
                return Some((open, end, label.to_string()));
            }
        }

        search = open + 1;
    }

    None
}

// Wraps the words in a link and keeps the selection on its label.
fn wrap_link_selection(
    text: &str,
    from: usize,
    to: usize,
    url: &str,
) -> Option<(String, usize, usize)> {
    let len = text.len();
    let (a, b) = (from.min(len), to.min(len));

    if a >= b || !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return None;
    }

    let (start, end, label) = match enclosed_link(text, a, b) {
        Some((start, end, label)) => (start, end, label),
        None => (a, b, text[a..b].to_string()),
    };
    // Rune's markdown link parser stops at the first `)`, so parentheses in an address are encoded.
    let address = url.replace('(', "%28").replace(')', "%29");
    let mut next = String::with_capacity(text.len() + address.len() + 4);

    next.push_str(&text[..start]);
    next.push('[');
    next.push_str(&label);
    next.push_str("](");
    next.push_str(&address);
    next.push(')');
    next.push_str(&text[end..]);

    let selected = start + 1;

    Some((next, selected, selected + label.len()))
}

fn wrap_edit_selection(edit: &mut TextEdit, url: &str) -> bool {
    let len = edit.text.len();
    let (a, b) = (
        edit.anchor.min(edit.focus).min(len),
        edit.anchor.max(edit.focus).min(len),
    );
    let Some((next, from, to)) = wrap_link_selection(&edit.text, a, b, url) else {
        return false;
    };

    edit.amend_text(next);
    edit.set_selection(from, to);

    true
}
