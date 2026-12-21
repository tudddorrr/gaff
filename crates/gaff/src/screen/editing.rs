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

/// One connector's dialog: its name and the boxes its service asks for, as the person types them.
#[derive(Clone)]
pub struct Edit {
    pub id: ConnectorId,
    pub source: Source,
    pub service: String,
    pub steps: Vec<Step>,
    pub name: TextEdit,
    pub boxes: Vec<Filled>,
    // Whether the name box stands empty, so the line under it stands.
    pub unnamed: bool,
    pub result: Option<Check>,
    pub checking: bool,
}

/// One box of a dialog: the field it fills, and what it holds.
#[derive(Clone)]
pub struct Filled {
    pub field: Box,
    pub edit: TextEdit,
}

impl Edit {
    // A box opens under dots when it holds a secret, and plain when it holds none, so it can be
    // typed in.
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

        Self {
            id: connector.id.clone(),
            source: connector.source,
            service: service.label.clone(),
            steps: service.steps.clone(),
            name: TextEdit::new(&connector.name),
            boxes,
            unnamed: false,
            result: None,
            checking: false,
        }
    }

    /// A step's link with the boxes filled in, or `None` when a box it names stands empty.
    pub fn link(&self, href: &str) -> Option<String> {
        http::connector::fill_link(href, &self.values())
    }

    /// What the dialog would save, in the shape the wire takes.
    pub fn values(&self) -> BTreeMap<String, String> {
        self.boxes
            .iter()
            .map(|box_of| {
                (
                    box_of.field.name.clone(),
                    box_of.edit.text.trim().to_string(),
                )
            })
            .collect()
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
    /// The level it reasons at, out of the ones its model lists. Empty sends none, so the model
    /// reasons at its own default.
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
        for id in self.selected_blocks() {
            if let Some(current) = self.blocks.iter_mut().find(|block| block.id == id) {
                current.kind = block;
                current.raw_kind = None;
            }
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

    // A mark on a selection across blocks adds to every block that lacks it when some lack it,
    // and comes off every block when all carry it. Each block's stretch shifts with the mark it
    // gains or loses, so the next press reads its place right.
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

            let (next, _, _) =
                markdown::toggle_mark(&block.edit.text, piece.from, piece.to, open, close);

            if next == block.edit.text {
                continue;
            }

            let shift = open.chars().count();
            let piece = &mut self.chosen[index];

            block.edit.amend_text(next);

            if is {
                piece.from = piece.from.saturating_sub(shift);
                piece.to = piece.to.saturating_sub(shift);
            } else {
                piece.from += shift;
                piece.to += shift;
            }
        }

        self.refresh_restored_marks();
        // A mark the menu put on is not a new selection: keep the menu standing where it is.
        self.menu_seen = self.selection_signature();
    }

    // Whether the words at `a..b` are the label of a markdown link, with the link's own range and
    // its address.
    pub(super) fn link_at(text: &str, a: usize, b: usize) -> Option<(usize, usize, String)> {
        if a == 0 || b > text.len() || !text[..a].ends_with('[') || !text[b..].starts_with("](") {
            return None;
        }

        let close = text[b + 2..].find(')')?;
        let url = text[b + 2..b + 2 + close].to_string();

        Some((a - 1, b + 2 + close + 1, url))
    }

    // Whether the bytes `a..b` lie in a markdown link: its whole label, part of that label, or
    // the whole link.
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

    /// Whether the selection already carries this mark, which the menu draws as pressed. A link
    /// selection carries Link when the words sit in a markdown link.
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

        self.refresh_restored_marks();
        self.menu_seen = self.selection_signature();
    }
}
