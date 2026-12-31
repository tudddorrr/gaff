use super::*;

// A selection menu waits this long after a selection settles.
const MENU_DELAY: Duration = Duration::from_millis(220);

// How long the block list stays up after the pointer leaves it and its row.
const BLOCK_LIST_HOLD: Duration = Duration::from_millis(120);

/// Which box of the agent form a failure belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Model,
    Key,
}

/// The surface a failure belongs to, so only tree failures offer Retry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Tree,
    Chat,
    Form,
    Document,
}

#[derive(Clone)]
pub struct Notice {
    pub at: Where,
    pub text: String,
    pub retry: Option<Retry>,
    pub undo: bool,
}

/// What a confirm does once the person agrees.
#[derive(Clone)]
pub enum Act {
    Row(Row),
    Connector(ConnectorId),
    Agent(AgentId),
}

#[derive(Clone)]
pub struct Confirm {
    pub act: Act,
    pub title: String,
    pub detail: Option<String>,
    // The word on the button, so removing a key does not read as deleting a document.
    pub verb: Message,
}

/// Which page of settings stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Agents,
    Connectors,
}

impl Screen {
    /// A field the person edits clears the words about it, so the line never outlives the fix.
    pub fn clear_field_error(&mut self, which: Field) {
        self.field_error.retain(|(at, _)| *at != which);
    }

    /// The words a box is owed, if it is one the form could not send.
    pub fn error(&self, which: Field) -> Option<Message> {
        self.field_error
            .iter()
            .find(|(at, _)| *at == which)
            .map(|(_, message)| message.clone())
    }

    // What the selection menu keys on to tell one selection from the next.
    pub(super) fn selection_signature(&self) -> (String, usize, usize, String) {
        let focused = self.focused();
        let chosen = self
            .chosen
            .iter()
            .map(|piece| format!("{}:{}:{}", piece.block, piece.from, piece.to))
            .collect::<Vec<_>>()
            .join("|");

        let (lead, anchor, focus) = match self
            .table_edit
            .as_ref()
            .filter(|edit| self.focused_block.as_deref() == Some(edit.block.as_str()))
        {
            Some(edit) => (
                format!("{}:{}:{}", edit.block, edit.row, edit.col),
                edit.edit.anchor,
                edit.edit.focus,
            ),
            None => (
                focused.map_or(String::new(), |block| block.id.clone()),
                focused.map_or(0, |block| block.edit.anchor),
                focused.map_or(0, |block| block.edit.focus),
            ),
        };

        (lead, anchor, focus, chosen)
    }

    // Whether any text is taken, in a field or across the read text.
    pub(super) fn has_selection(&self) -> bool {
        !self.chosen.is_empty()
            || self.table_edit.as_ref().is_some_and(|edit| {
                self.focused_block.as_deref() == Some(edit.block.as_str())
                    && edit.edit.anchor != edit.edit.focus
            })
            || self.focused_block.as_ref().is_some_and(|id| {
                self.blocks
                    .iter()
                    .any(|block| &block.id == id && block.edit.anchor != block.edit.focus)
            })
    }

    /// Notes the pointer over the block row or list, so the list stands while either is hovered.
    pub fn set_menu_hover(&mut self, trigger: Option<bool>, list: Option<bool>) {
        if let Some(inside) = trigger {
            self.trigger_hover = inside;
        }

        if let Some(inside) = list {
            self.list_hover = inside;
        }

        if self.trigger_hover || self.list_hover {
            self.menu_blocks = true;
            self.block_list_close = None;
        }
    }

    /// Hides the block list once neither it nor its row is hovered.
    pub fn settle_block_list(&mut self, seconds: f64, tx: &mut rune::Tx) -> bool {
        if !self.menu_blocks {
            self.block_list_close = None;

            return false;
        }

        if self.trigger_hover || self.list_hover {
            self.block_list_close = None;

            return false;
        }

        match self.block_list_close {
            Some(at) if seconds >= at => {
                self.menu_blocks = false;
                self.block_list_close = None;

                true
            }
            Some(at) => {
                tx.wake_after(Duration::from_secs_f64((at - seconds).max(0.0)));

                false
            }
            None => {
                self.block_list_close = Some(seconds + BLOCK_LIST_HOLD.as_secs_f64());
                tx.wake_after(BLOCK_LIST_HOLD);

                false
            }
        }
    }

    /// Where the selection menu stands for the current selection, once it has been placed.
    pub fn menu_spot(&self) -> Option<(f32, f32)> {
        self.menu_spot.get()
    }

    /// Pins the selection menu at (x, y) for the current selection.
    pub fn pin_menu(&self, x: f32, y: f32) {
        self.menu_spot.set(Some((x, y)));
    }

    /// Notes whether a press is still dragging the selection.
    pub fn selection_dragged(&mut self, dragging: bool) {
        if dragging {
            self.menu_dragging = true;
        } else if self.menu_dragging {
            self.menu_dragging = false;
            self.menu_restart = true;
        }
    }

    /// Settles the slash query and the selection menu's delay.
    pub fn settle_menus(&mut self, seconds: f64, tx: &mut rune::Tx) -> bool {
        self.settle_code_controls();

        let query = self.slash_query().to_string();

        if let Some(slash) = self.slash.as_mut()
            && slash.query != query
        {
            slash.query = query;
            slash.pick = 0;

            if let Some(block) = crate::ui::blocks::hits(&slash.query).first() {
                tx.scroll_into_view_in("slash-menu", format!("pick-{}", block.name()));
            }
        }

        if let Some(slash) = &self.slash {
            let gone = match self.blocks.iter().find(|block| block.id == slash.block) {
                Some(block) => {
                    let at = block.edit.focus.min(block.edit.text.len());

                    at <= slash.at
                        || slash.at >= block.edit.text.len()
                        || !block.edit.text[slash.at..].starts_with('/')
                        || self.slash_query().contains('\n')
                }
                None => true,
            };

            if gone {
                self.slash = None;
            }
        }

        let mut changed = false;

        // The link prompt keeps the formatting menu standing where it opened it.
        if self.linking.is_some() {
            if let Some(linking) = self.linking.as_mut() {
                let query = linking.url.text.clone();

                if linking.seen != query {
                    linking.seen = query;
                    linking.pick = 0;
                    linking.pin = None;

                    return true;
                }
            }

            return changed;
        }

        let now = self.selection_signature();

        if now != self.menu_seen {
            self.menu_seen = now;
            self.menu_closed = false;
            self.menu_blocks = false;
            self.trigger_hover = false;
            self.list_hover = false;
            self.block_list_close = None;
            self.menu_spot.set(None);
            self.menu_after = seconds + MENU_DELAY.as_secs_f64();

            if self.menu_ready {
                self.menu_ready = false;
                changed = true;
            }
        }

        if self.menu_dragging {
            self.menu_restart = false;
            self.menu_after = seconds + MENU_DELAY.as_secs_f64();

            if self.menu_ready {
                self.menu_ready = false;
                changed = true;
            }

            tx.wake_after(MENU_DELAY);

            return changed;
        }

        if self.menu_restart {
            self.menu_restart = false;
            self.menu_after = seconds + MENU_DELAY.as_secs_f64();

            if self.menu_ready {
                self.menu_ready = false;
                changed = true;
            }
        }

        if !self.has_selection() {
            return changed;
        }

        let ready = seconds >= self.menu_after;

        if ready != self.menu_ready {
            self.menu_ready = ready;
            changed = true;
        }

        if !ready {
            let left = (self.menu_after - seconds).max(0.0);
            tx.wake_after(Duration::from_secs_f64(left));
        }

        changed
    }
}
