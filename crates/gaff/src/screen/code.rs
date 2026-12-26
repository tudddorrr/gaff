use super::*;

const CODE_INDENT: &str = "  ";

impl Screen {
    /// Keeps the code language picker and title field tied to a code block that still holds them,
    /// and restarts the code language list's highlight when the query narrows.
    pub fn settle_code_controls(&mut self) {
        if let Some(pick) = self.code_language.as_mut() {
            let query = pick.query.text.clone();

            if pick.seen != query {
                pick.seen = query;
                pick.pick = 0;
            }
        }

        if let Some(id) = &self.code_title_block
            && !self
                .blocks
                .iter()
                .any(|block| &block.id == id && block.kind == Block::Code)
        {
            self.code_title_block = None;
            self.code_title = TextEdit::default();
        }

        if let Some(pick) = &self.code_language
            && !self
                .blocks
                .iter()
                .any(|block| block.id == pick.block && block.kind == Block::Code)
        {
            self.code_language = None;
        }
    }

    /// Indents the code block at the caret, or every line its selection touches, by one level.
    pub fn indent_code(&mut self, id: &str) -> bool {
        let Some(index) = self.code_block(id) else {
            return false;
        };
        let (a, b) = focus_range(&self.blocks[index].edit);
        let text = self.blocks[index].edit.text.clone();
        let edits: Vec<(usize, usize, &str)> = match a == b {
            true => vec![(a, 0, CODE_INDENT)],
            false => touched_line_starts(&text, a, b)
                .into_iter()
                .map(|at| (at, 0, CODE_INDENT))
                .collect(),
        };

        self.close_typing_run();
        apply_line_edits(&mut self.blocks[index].edit, &text, &edits);

        true
    }

    /// Outdents the code line at the caret, or every line its selection touches, by one level.
    pub fn outdent_code(&mut self, id: &str) -> bool {
        let Some(index) = self.code_block(id) else {
            return false;
        };
        let (a, b) = focus_range(&self.blocks[index].edit);
        let text = self.blocks[index].edit.text.clone();
        let edits: Vec<(usize, usize, &str)> = match a == b {
            true => {
                let at = line_start(&text, a);
                let removed = outdent_len(&text[at..]);

                (removed > 0)
                    .then_some((at, removed, ""))
                    .into_iter()
                    .collect()
            }
            false => touched_line_starts(&text, a, b)
                .into_iter()
                .filter_map(|at| {
                    let removed = outdent_len(&text[at..]);

                    (removed > 0).then_some((at, removed, ""))
                })
                .collect(),
        };

        if edits.is_empty() {
            return false;
        }

        self.close_typing_run();
        apply_line_edits(&mut self.blocks[index].edit, &text, &edits);

        true
    }

    fn code_block(&self, id: &str) -> Option<usize> {
        self.blocks
            .iter()
            .position(|block| block.id == id && block.kind == Block::Code)
    }

    pub fn code_language_hits(&self) -> Vec<&'static crate::code_language::CodeLanguage> {
        let query = self
            .code_language
            .as_ref()
            .map_or("", |pick| pick.query.text.as_str());

        crate::code_language::hits(query)
    }

    /// Opens the code language picker on one code block.
    pub fn open_code_language(&mut self, id: &str) -> bool {
        self.commit_code_title();
        let Some(index) = self.code_block(id) else {
            return false;
        };

        if self.block_locked(index) {
            return false;
        }

        let pick = crate::code_language::position(self.blocks[index].code_language.as_deref());

        self.code_language = Some(CodeLanguagePick {
            block: id.to_string(),
            query: TextEdit::default(),
            pick,
            seen: String::new(),
        });

        true
    }

    /// Closes the code language picker and gives the block its caret back.
    pub fn close_code_language(&mut self) {
        let Some(pick) = self.code_language.take() else {
            return;
        };
        let caret = self
            .blocks
            .iter()
            .find(|block| block.id == pick.block && block.kind == Block::Code)
            .map(|block| block.edit.focus.min(block.edit.text.len()));

        if let Some(caret) = caret {
            self.focus_block(&pick.block, caret);
        }
    }

    /// Moves the picker's highlight by one row, wrapping at both ends.
    pub fn code_language_step(&mut self, by: isize, tx: &mut rune::Tx) {
        let found = self.code_language_hits();
        let Some(pick) = self.code_language.as_mut() else {
            return;
        };

        if found.is_empty() {
            return;
        }

        pick.pick = (pick.pick as isize + by).rem_euclid(found.len() as isize) as usize;
        let key = format!(
            "code-language-{}",
            match found[pick.pick].token {
                "" => "plain",
                token => token,
            }
        );

        tx.scroll_into_view(key);
    }

    /// Applies the code language the picker has under the highlight.
    pub fn code_language_pick(&mut self) {
        let Some(pick) = self.code_language.as_ref() else {
            return;
        };
        let found = self.code_language_hits();

        if found.is_empty() {
            return;
        }

        let index = pick.pick.min(found.len() - 1);
        let token = found[index].token;
        let block = pick.block.clone();

        self.choose_code_language(&block, token);
    }

    /// Opens the title field on one code block.
    pub fn start_code_title(&mut self, id: &str) -> bool {
        let Some(index) = self.code_block(id) else {
            return false;
        };

        if self.block_locked(index) {
            return false;
        }

        let title = self.blocks[index].title.clone().unwrap_or_default();

        self.code_title = TextEdit::new(&title);
        self.code_title_block = Some(id.to_string());

        true
    }

    /// Saves the code title field, removing the title when the field is empty.
    pub fn commit_code_title(&mut self) {
        let Some(block_id) = self.code_title_block.take() else {
            return;
        };
        let title = self.code_title.text.trim().to_string();
        let next = match title.is_empty() {
            true => None,
            false => Some(title),
        };
        let mut changed = false;

        if let Some(block) = self
            .blocks
            .iter_mut()
            .find(|block| block.id == block_id && block.kind == Block::Code)
            && block.title != next
        {
            block.title = next;
            changed = true;
        }

        self.code_title = TextEdit::default();

        if changed {
            self.close_typing_run();
        }
    }

    /// Saves the code title field on Enter and puts the caret back in the code block.
    pub fn submit_code_title(&mut self) {
        let block = self.code_title_block.clone();

        self.commit_code_title();

        if let Some(block) = block {
            self.focus_code_block(&block);
        }
    }

    /// Closes the code title field without saving it and puts the caret back in the code block.
    pub fn cancel_code_title(&mut self) {
        let Some(block) = self.code_title_block.take() else {
            return;
        };

        self.code_title = TextEdit::default();
        self.focus_code_block(&block);
    }

    fn focus_code_block(&mut self, id: &str) {
        let caret = self
            .blocks
            .iter()
            .find(|block| block.id == id && block.kind == Block::Code)
            .map(|block| block.edit.focus.min(block.edit.text.len()));

        if let Some(caret) = caret {
            self.focus_block(id, caret);
        }
    }

    /// Sets one code block's code language, with an empty token for Plain text, and closes the picker.
    pub fn choose_code_language(&mut self, id: &str, token: &str) {
        let next = match token.trim() {
            "" => None,
            word => Some(word.to_string()),
        };
        let mut changed = false;

        if let Some(block) = self
            .blocks
            .iter_mut()
            .find(|block| block.id == id && block.kind == Block::Code)
            && block.code_language != next
        {
            block.code_language = next;
            changed = true;
        }

        if changed {
            self.close_typing_run();
        }

        self.close_code_language();
    }
}

fn focus_range(edit: &TextEdit) -> (usize, usize) {
    (edit.anchor.min(edit.focus), edit.anchor.max(edit.focus))
}

fn apply_line_edits(edit: &mut TextEdit, text: &str, edits: &[(usize, usize, &str)]) {
    let anchor = edit.anchor.min(text.len());
    let focus = edit.focus.min(text.len());
    let mut next = String::with_capacity(text.len() + edits.len() * CODE_INDENT.len());
    let mut cursor = 0;

    for &(at, removed, inserted) in edits {
        next.push_str(&text[cursor..at]);
        next.push_str(inserted);
        cursor = at + removed;
    }

    next.push_str(&text[cursor..]);
    edit.amend_text(next);
    edit.set_selection(map_offset(anchor, edits), map_offset(focus, edits));
}

fn map_offset(offset: usize, edits: &[(usize, usize, &str)]) -> usize {
    let mut shifted = offset as isize;

    for &(at, removed, inserted) in edits {
        let end = at + removed;

        if offset >= end {
            shifted += inserted.len() as isize - removed as isize;
        } else if offset > at {
            return (at as isize + shifted - offset as isize).max(0) as usize;
        } else {
            break;
        }
    }

    shifted.max(0) as usize
}

fn touched_line_starts(text: &str, from: usize, to: usize) -> Vec<usize> {
    let first = line_start(text, from);
    let last = line_start(text, to.saturating_sub(1));
    let mut starts = vec![first];
    let mut at = first;

    while at < last {
        let Some(next) = text[at..last].find('\n') else {
            break;
        };

        at += next + 1;
        starts.push(at);
    }

    starts
}

fn line_start(text: &str, at: usize) -> usize {
    let end = at.min(text.len());

    text.as_bytes()[..end]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |newline| newline + 1)
}

fn outdent_len(rest: &str) -> usize {
    if rest.starts_with('\t') {
        1
    } else {
        rest.bytes()
            .take(2)
            .take_while(|&byte| byte == b' ')
            .count()
    }
}
