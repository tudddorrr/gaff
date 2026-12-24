use super::*;

const CODE_INDENT: &str = "  ";

impl Screen {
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
