use std::collections::BTreeMap;

use super::*;

/// A mark the selection menu puts on a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Link,
    Clear,
}

impl Mark {
    // Every mark, in the order the menu draws them.
    pub const ALL: [Mark; 7] = [
        Mark::Bold,
        Mark::Italic,
        Mark::Underline,
        Mark::Code,
        Mark::Link,
        Mark::Strike,
        Mark::Clear,
    ];

    /// The markdown that opens and closes around the words, for the marks that wrap.
    pub fn wrap(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Mark::Bold => ("**", "**"),
            Mark::Italic => ("*", "*"),
            Mark::Underline => ("<u>", "</u>"),
            Mark::Strike => ("~~", "~~"),
            Mark::Code => ("`", "`"),
            Mark::Link | Mark::Clear => return None,
        })
    }

    /// The chord that puts the mark on, when it has one.
    pub fn spec(self) -> Option<&'static str> {
        match self {
            Mark::Bold => Some("mod+b"),
            Mark::Italic => Some("mod+i"),
            Mark::Underline => Some("mod+u"),
            Mark::Strike => Some("mod+shift+s"),
            Mark::Code => Some("mod+e"),
            Mark::Link | Mark::Clear => None,
        }
    }

    pub fn chord(self) -> Option<rune::Chord> {
        Some(
            self.spec()?
                .parse()
                .expect("a chord this app writes parses"),
        )
    }
}

/// One connector's dialog: its name, the boxes its service asks for, and the token box a server
/// that asks for one adds, as the person types them.
#[derive(Clone)]
pub struct Edit {
    pub id: ConnectorId,
    pub source: Source,
    pub service: String,
    // The example the name box shows while it stands empty.
    pub placeholder: String,
    pub name: TextEdit,
    pub boxes: Vec<Filled>,
    // The box a server that wants a token draws, which no service ships as its own field.
    pub token: TextEdit,
    // Whether the server the row points at takes a token, learned from Connect.
    pub wants_token: bool,
    // Whether a Connect press is still to answer, which holds Save shut.
    pub connecting: bool,
    // Whether the row holds a finished sign-in, which is what lets Save write it.
    pub connected: bool,
    // Whether the name box stands empty, so the line under it stands.
    pub unnamed: bool,
    pub result: Option<Check>,
}

/// One box of a dialog: the field it fills, and what it holds.
#[derive(Clone)]
pub struct Filled {
    pub field: Box,
    pub edit: TextEdit,
}

impl Edit {
    // A box opens under dots when it holds a secret and plain when it does not.
    pub(super) fn new(connector: &Connector, service: &Service) -> Self {
        let boxes = service
            .fields
            .iter()
            .map(|field| {
                let held = connector
                    .values
                    .get(&field.name)
                    .cloned()
                    .unwrap_or_default();
                let mut edit = TextEdit::new(&held);

                edit.set_revealed(!field.secret || held.is_empty());

                Filled {
                    field: field.clone(),
                    edit,
                }
            })
            .collect();

        // A token box opens plain while it holds nothing, so a person can type into it and a
        // screen reader can name it. A stored token opens under dots.
        let held = connector.values.get("token").cloned().unwrap_or_default();
        let mut token = TextEdit::new(&held);

        token.set_revealed(held.is_empty());

        let auth = connector
            .values
            .get("auth")
            .map(String::as_str)
            .unwrap_or("");
        let expired = connector.values.get("reconnect").map(String::as_str) == Some("true");
        let held_token = connector
            .values
            .get("token")
            .map(String::as_str)
            .unwrap_or("");
        let signed_in = match auth {
            "none" => true,
            "oauth" => connector
                .values
                .get("access_token")
                .is_some_and(|one| !one.is_empty()),
            "token" | "header" => !held_token.is_empty(),
            _ => false,
        };

        Self {
            id: connector.id.clone(),
            source: connector.source,
            service: service.label.clone(),
            placeholder: service.placeholder.clone(),
            name: TextEdit::new(&connector.name),
            boxes,
            token,
            wants_token: auth == "token" || auth == "header",
            connecting: false,
            connected: signed_in && !expired,
            unnamed: false,
            result: None,
        }
    }

    /// What the dialog would save, in the shape the wire takes. The token rides along when the
    /// server asked for one, so an empty box clears what the row holds.
    pub fn values(&self) -> BTreeMap<String, String> {
        let mut values: BTreeMap<String, String> = self
            .boxes
            .iter()
            .map(|box_of| {
                (
                    box_of.field.name.clone(),
                    box_of.edit.text.trim().to_string(),
                )
            })
            .collect();

        if self.wants_token || !self.token.text.trim().is_empty() {
            values.insert("token".to_string(), self.token.text.trim().to_string());
        }

        values
    }
}

/// One agent as the form holds it, and the two pickers it opens.
pub struct Form {
    /// The agent this form saves, or none while it makes a new one.
    pub id: Option<AgentId>,
    pub provider: String,
    pub name: TextEdit,
    pub instructions: TextEdit,
    /// The model the person chose, by the catalog's own id for it.
    pub model: String,
    /// The level it reasons at; empty sends none for the model's own default.
    pub effort: String,
    pub key: TextEdit,
    // Whether the key's box draws its value as dots until a person asks to see it.
    pub reveal: bool,
    pub result: Option<http::agent::Check>,
    pub checking: bool,
    pub model_pick: ComboboxState,
    // Whether the effort's list stands open.
    pub effort_open: bool,
}

impl Form {
    /// A new agent, empty but for the subscription it is added under.
    pub(super) fn new(provider: &str) -> Self {
        Self {
            id: None,
            provider: provider.to_string(),
            name: TextEdit::default(),
            instructions: TextEdit::default(),
            model: String::new(),
            effort: String::new(),
            key: TextEdit::default(),
            reveal: true,
            result: None,
            checking: false,
            model_pick: ComboboxState::default(),
            effort_open: false,
        }
    }

    pub(super) fn edit(agent: &Agent) -> Self {
        Self {
            id: Some(agent.id.clone()),
            provider: agent.provider.clone(),
            name: TextEdit::new(&agent.name),
            instructions: TextEdit::new(agent.instructions.as_deref().unwrap_or("")),
            model: agent.model.clone(),
            effort: agent.effort.clone().unwrap_or_default(),
            key: TextEdit::default(),
            reveal: true,
            result: None,
            checking: false,
            model_pick: ComboboxState::default(),
            effort_open: false,
        }
    }
}

impl Screen {
    /// Gives every block the selection touches the kind a menu chose.
    pub fn set_block(&mut self, block: Block) {
        let mut focused_divider = false;
        let mut last_divider = None;

        for id in self.selected_blocks() {
            if let Some(index) = self.blocks.iter().position(|block| block.id == id) {
                let was_table = self.blocks[index].kind == Block::Table;

                if block == Block::Task(false) && matches!(self.blocks[index].kind, Block::Task(_))
                {
                    continue;
                }

                let focused = self.focused_block.as_deref() == Some(id.as_str());
                let current = &mut self.blocks[index];

                current.set_kind(block);

                if block == Block::Table && !was_table {
                    let table = markdown::Table::from_lines(&current.edit.text);

                    current.edit.amend_text(table.serialize());
                    current.edit.set_caret(0);
                }

                if !block.is_list() {
                    current.depth = 0;
                }

                if block == Block::Divider {
                    current.edit.amend_text(String::new());
                    current.edit.set_caret(0);
                    last_divider = Some(last_divider.map_or(index, |old: usize| old.max(index)));

                    if focused {
                        focused_divider = true;
                    }
                }
            }
        }

        if focused_divider && let Some(index) = last_divider {
            self.focus_under_divider(index);
        }

        if let Some(id) = self.focused_block.clone() {
            self.sync_table_focus(&id);
        }

        self.refresh_restored_marks();
    }

    /// Wraps the selection in a mark, or takes the mark off when it already closes around it.
    pub fn toggle_mark(&mut self, mark: Mark) {
        let Some((open, close)) = mark.wrap() else {
            return;
        };

        if !self.chosen.is_empty() {
            self.toggle_chosen_mark(open, close);

            return;
        }

        if let Some(id) = self.focused_block.clone().filter(|id| {
            self.table_edit
                .as_ref()
                .is_some_and(|edit| &edit.block == id)
        }) {
            if let Some(edit) = self.table_edit.as_mut() {
                let (a, b) = (
                    edit.edit.anchor.min(edit.edit.focus),
                    edit.edit.anchor.max(edit.edit.focus),
                );
                let (next, from, to) = markdown::toggle_mark(&edit.edit.text, a, b, open, close);

                if next == edit.edit.text {
                    return;
                }

                edit.edit.amend_text(next);
                edit.edit.set_selection(from, to);
            }

            self.edit_table_cell(&id);
            self.menu_seen = self.selection_signature();

            return;
        }

        let Some(block) = self.focused_mut() else {
            return;
        };
        let (a, b) = (
            block.edit.anchor.min(block.edit.focus),
            block.edit.anchor.max(block.edit.focus),
        );
        let (next, from, to) = markdown::toggle_mark(&block.edit.text, a, b, open, close);

        if next == block.edit.text {
            return;
        }

        block.edit.amend_text(next);
        block.edit.set_selection(from, to);
        // A mark the menu put on is not a new selection: keep the menu standing where it is.
        self.menu_seen = self.selection_signature();
    }

    // A mark goes on blocks that lack it and off when all carry it, shifting each piece in step.
    pub(super) fn toggle_chosen_mark(&mut self, open: &str, close: &str) {
        let all = self.chosen.iter().all(|piece| {
            self.blocks
                .iter()
                .find(|block| block.id == piece.block)
                .is_some_and(|block| {
                    markdown::carries_mark(&block.edit.text, piece.from, piece.to, open, close)
                })
        });

        for index in 0..self.chosen.len() {
            let piece = self.chosen[index].clone();
            let Some(at) = self.blocks.iter().position(|block| block.id == piece.block) else {
                continue;
            };
            let block = &mut self.blocks[at];
            let is = markdown::carries_mark(&block.edit.text, piece.from, piece.to, open, close);

            if is != all {
                continue;
            }

            let (next, from, to) =
                markdown::toggle_mark(&block.edit.text, piece.from, piece.to, open, close);

            if next == block.edit.text {
                continue;
            }

            block.edit.amend_text(next);
            self.chosen[index].from = from;
            self.chosen[index].to = to;
        }

        self.reconcile_table_edit();
        self.refresh_restored_marks();
        // A mark the menu put on is not a new selection: keep the menu standing where it is.
        self.menu_seen = self.selection_signature();
    }

    // The words at `a..b` as a markdown link label, with the link's range and address.
    pub(super) fn link_at(text: &str, a: usize, b: usize) -> Option<(usize, usize, String)> {
        if a == 0 || b > text.len() || !text[..a].ends_with('[') || !text[b..].starts_with("](") {
            return None;
        }

        let close = text[b + 2..].find(')')?;
        let url = text[b + 2..b + 2 + close].to_string();

        Some((a - 1, b + 2 + close + 1, url))
    }

    // Whether the bytes `a..b` lie inside a markdown link.
    pub(super) fn in_link(text: &str, a: usize, b: usize) -> bool {
        if b > text.len() || a >= b || Self::link_at(text, a, b).is_some() {
            return true;
        }

        if text[a..b].starts_with('[') && text[a..b].contains("](") && text[a..b].ends_with(')') {
            return true;
        }

        if let Some(open) = text[..a].rfind('[') {
            return !text[open..a].contains(']') && text[b..].contains("](");
        }

        false
    }

    /// Whether the selection already carries this mark, which the menu draws as pressed.
    pub fn marked(&self, mark: Mark) -> bool {
        if mark == Mark::Link {
            let inside = |text: &str, a: usize, b: usize| Self::in_link(text, a, b);

            if !self.chosen.is_empty() {
                return self.chosen.iter().all(|piece| {
                    self.blocks
                        .iter()
                        .find(|block| block.id == piece.block)
                        .is_some_and(|block| inside(&block.edit.text, piece.from, piece.to))
                });
            }

            if let Some(edit) = self
                .table_edit
                .as_ref()
                .filter(|edit| self.focused_block.as_deref() == Some(edit.block.as_str()))
            {
                let (a, b) = (
                    edit.edit.anchor.min(edit.edit.focus),
                    edit.edit.anchor.max(edit.edit.focus),
                );

                return inside(&edit.edit.text, a, b);
            }

            let Some(block) = self.focused() else {
                return false;
            };
            let (a, b) = (
                block.edit.anchor.min(block.edit.focus),
                block.edit.anchor.max(block.edit.focus),
            );

            return inside(&block.edit.text, a, b);
        }

        let Some((open, close)) = mark.wrap() else {
            return false;
        };

        if !self.chosen.is_empty() {
            return self.chosen.iter().all(|piece| {
                self.blocks
                    .iter()
                    .find(|block| block.id == piece.block)
                    .is_some_and(|block| {
                        markdown::carries_mark(&block.edit.text, piece.from, piece.to, open, close)
                    })
            });
        }

        if let Some(edit) = self
            .table_edit
            .as_ref()
            .filter(|edit| self.focused_block.as_deref() == Some(edit.block.as_str()))
        {
            let (a, b) = (
                edit.edit.anchor.min(edit.edit.focus),
                edit.edit.anchor.max(edit.edit.focus),
            );

            return markdown::carries_mark(&edit.edit.text, a, b, open, close);
        }

        let Some(block) = self.focused() else {
            return false;
        };
        let (a, b) = (
            block.edit.anchor.min(block.edit.focus),
            block.edit.anchor.max(block.edit.focus),
        );

        markdown::carries_mark(&block.edit.text, a, b, open, close)
    }

    /// Takes every mark off the selection, in the field or across the blocks it covers.
    pub fn clear_formatting(&mut self) {
        if self.chosen.is_empty() {
            if let Some(id) = self.focused_block.clone().filter(|id| {
                self.table_edit
                    .as_ref()
                    .is_some_and(|edit| &edit.block == id)
            }) {
                if let Some(edit) = self.table_edit.as_mut() {
                    let (a, b) = (
                        edit.edit.anchor.min(edit.edit.focus),
                        edit.edit.anchor.max(edit.edit.focus),
                    );
                    let (next, from, to) = markdown::clear_marks(&edit.edit.text, a, b);

                    if next == edit.edit.text {
                        return;
                    }

                    edit.edit.amend_text(next);
                    edit.edit.set_selection(from, to);
                }

                self.edit_table_cell(&id);
                self.menu_seen = self.selection_signature();

                return;
            }

            let Some(block) = self.focused_mut() else {
                return;
            };
            let (a, b) = (
                block.edit.anchor.min(block.edit.focus),
                block.edit.anchor.max(block.edit.focus),
            );
            let (next, from, to) = markdown::clear_marks(&block.edit.text, a, b);

            if next == block.edit.text {
                return;
            }

            block.edit.amend_text(next);
            block.edit.set_selection(from, to);
            self.menu_seen = self.selection_signature();

            return;
        }

        for index in 0..self.chosen.len() {
            let piece = self.chosen[index].clone();
            let Some(block) = self.blocks.iter_mut().find(|block| block.id == piece.block) else {
                continue;
            };
            let (next, from, to) = markdown::clear_marks(&block.edit.text, piece.from, piece.to);

            if next == block.edit.text {
                continue;
            }

            block.edit.amend_text(next);
            self.chosen[index].from = from;
            self.chosen[index].to = to;
        }

        self.reconcile_table_edit();
        self.refresh_restored_marks();
        self.menu_seen = self.selection_signature();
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
