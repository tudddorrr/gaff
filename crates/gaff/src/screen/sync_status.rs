use super::*;

/// One document as it stood before or after an operation across blocks, so undo can put back
/// every block the operation took.
#[derive(Clone)]
pub(super) struct DocumentSnapshot {
    blocks: Vec<LiveBlock>,
    focus: Option<(String, usize)>,
    chosen: Vec<Chosen>,
    marks: Vec<rune::TextMark>,
    text: String,
}

pub(super) struct DocumentStep {
    before: DocumentSnapshot,
    after: DocumentSnapshot,
    // The block a typing run lands in, and whether the run has closed at a word boundary.
    typing: Option<String>,
    closed: bool,
}

#[derive(Clone)]
pub struct Status {
    // A debug build puts it on screen; a release build does not.
    pub address: Option<String>,
    pub detail: Option<Message>,
}

// The step a run reports, as the code it puts in awareness. A code this build does not know
// reads as thinking, so a newer run never stands silent here. A write step names its place
// when the run reports one.
pub(super) fn progress_message(code: &str, place: Option<&Place>) -> Message {
    let _ = place;

    match code {
        "insert_markdown" => Message::AgentWritingBlock,
        "replace_region" => Message::AgentRewritingBlock,
        "delete_region" => Message::AgentRemovingBlock,
        "read_document" => Message::AgentReadingDocument,
        "read_trello_card" => Message::AgentReadingCard,
        "list_trello_cards" => Message::AgentListingCards,
        "list_used_context" => Message::AgentCheckingSources,
        "edit_block" => Message::AgentEditingBlock,
        "lock_blocks" => Message::AgentLockingBlock,
        "unlock_blocks" => Message::AgentUnlockingBlock,
        _ => Message::AgentThinking,
    }
}

// The server names a refusal, and the words for it live in `crate::text`.
pub(super) fn refusal(code: &str) -> Message {
    match code {
        "folder_cycle" => Message::FolderCycle,
        "no_such_agent" => Message::NoAgent,
        "unknown_provider" => Message::Failed,
        "agent_busy" => Message::AgentBusy,
        "agent_not_set_up" => Message::AgentNotSetUp,
        "no_such_document" => Message::NoDocument,
        "no_such_folder" => Message::NoFolder,
        "no_such_connector" => Message::NoConnector,
        _ => Message::Failed,
    }
}

pub(super) fn status(
    found: Option<&discovery::Server>,
    reachable: bool,
    user: &Option<UserId>,
) -> Status {
    match found {
        Some(server) if reachable && user.is_none() => Status {
            address: Some(server.http.clone()),
            detail: Some(Message::NotSetUp),
        },
        Some(server) if reachable => Status {
            address: Some(server.http.clone()),
            detail: None,
        },
        Some(server) => Status {
            address: Some(server.http.clone()),
            detail: Some(Message::NotAvailable),
        },
        None => Status {
            address: None,
            detail: Some(Message::NotAvailable),
        },
    }
}

impl Screen {
    pub(super) fn document_snapshot(&self) -> DocumentSnapshot {
        let focus = match &self.focused_block {
            Some(id) => self
                .blocks
                .iter()
                .find(|block| &block.id == id)
                .map(|block| (id.clone(), block.edit.focus)),
            None => self.blocks.iter().find_map(|block| {
                self.chosen
                    .iter()
                    .find(|piece| piece.block == block.id)
                    .map(|piece| (block.id.clone(), piece.from))
            }),
        }
        .or_else(|| {
            self.blocks
                .first()
                .map(|block| (block.id.clone(), block.edit.focus))
        });

        DocumentSnapshot {
            blocks: self.blocks.clone(),
            focus,
            chosen: self.chosen.clone(),
            marks: self.selection_marks.clone(),
            text: self.selection_text.clone(),
        }
    }

    pub(super) fn typing_extension(
        previous: &DocumentSnapshot,
        current: &DocumentSnapshot,
    ) -> Option<(String, String)> {
        let focused = current.focus.as_ref()?.0.clone();

        if previous.blocks.len() != current.blocks.len() || previous.blocks.is_empty() {
            return None;
        }

        let mut appended = None;

        for (then, now) in previous.blocks.iter().zip(&current.blocks) {
            if then.id != now.id
                || then.kind != now.kind
                || then.raw_kind != now.raw_kind
                || then.region != now.region
                || then.owner != now.owner
                || then.alt != now.alt
            {
                return None;
            }

            if then.id == focused {
                let rest = now.edit.text.strip_prefix(&then.edit.text)?;

                if rest.is_empty() {
                    return None;
                }

                appended = Some(rest.to_string());
            } else if then.edit.text != now.edit.text {
                return None;
            }
        }

        appended.map(|suffix| (focused, suffix))
    }

    pub(super) fn push_history_step(
        &mut self,
        previous: DocumentSnapshot,
        current: DocumentSnapshot,
        hint: Option<(String, bool)>,
    ) {
        let extension = Self::typing_extension(&previous, &current);
        let mut typing = None;
        let mut closed = true;

        if let Some((block, suffix)) = extension {
            typing = Some(block.clone());
            closed = suffix.chars().any(char::is_whitespace);

            if let Some(last) = self.history_undo.last_mut()
                && last.typing.as_deref() == Some(block.as_str())
                && !last.closed
            {
                last.after = current;
                last.closed = closed;

                return;
            }
        } else if let Some((block, hint_closed)) = hint {
            typing = Some(block);
            closed = hint_closed;
        }

        self.history_undo.push(DocumentStep {
            before: previous,
            after: current,
            typing,
            closed,
        });
        self.history_redo.clear();
    }

    /// Records the change the frame made into the one history, coalescing a typing run until a
    /// space or line end closes it.
    pub(crate) fn sync_history(&mut self) {
        let current = self.document_snapshot();
        let Some(previous) = self.history_tracked.clone() else {
            self.history_tracked = Some(current);

            return;
        };

        if Self::committed_digest(&previous.blocks) != Self::committed_digest(&current.blocks) {
            let hint = self.pending_typing.take();

            self.push_history_step(previous, current.clone(), hint);
        } else {
            self.pending_typing = None;
        }

        self.history_tracked = Some(current);
    }

    /// The marks an undone selection paints itself when it cannot be set through the runtime.
    pub fn restored_marks(&self) -> &[rune::TextMark] {
        &self.restored_marks
    }

    /// Drops the document's own selection state, including one undo put back without the runtime.
    pub fn clear_selection(&mut self) {
        self.chosen.clear();
        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();
    }

    /// The copied words of an undone selection the runtime does not hold.
    pub fn restored_copy(&self) -> &str {
        &self.restored_text
    }

    pub(super) fn visible_span(&self, block: &LiveBlock, kit: &rune_kit::Kit) -> (usize, usize) {
        let read = markdown::block_read(block.kind, &block.edit.text, kit);

        (
            read.raw_at(&block.edit.text, 0),
            read.raw_end(&block.edit.text, read.shown.len()),
        )
    }

    pub(super) fn restore_selection(&self, chosen: &[Chosen], tx: &mut rune::Tx) -> bool {
        let kit = crate::theme::kit(true);
        let covers = |block: &LiveBlock, piece: &Chosen| {
            let (from, to) = self.visible_span(block, &kit);

            from < to && piece.from <= from && piece.to >= to
        };

        let all = !self.blocks.is_empty()
            && self.blocks.iter().all(|block| {
                chosen
                    .iter()
                    .find(|piece| piece.block == block.id)
                    .is_some_and(|piece| covers(block, piece))
            });

        if all {
            tx.select_all_text("blocks");

            return true;
        }

        if let Some(first) = self
            .blocks
            .iter()
            .find(|block| chosen.iter().any(|piece| piece.block == block.id))
            && let Some(key) = self.list_key(&first.id)
        {
            let list: Vec<&LiveBlock> = self
                .blocks
                .iter()
                .filter(|block| self.list_key(&block.id).as_deref() == Some(key.as_str()))
                .collect();
            let all_list = !list.is_empty()
                && list.iter().all(|block| {
                    chosen
                        .iter()
                        .find(|piece| piece.block == block.id)
                        .is_some_and(|piece| covers(block, piece))
                })
                && chosen.iter().all(|piece| {
                    self.blocks
                        .iter()
                        .find(|block| block.id == piece.block)
                        .is_some_and(|block| {
                            self.list_key(&block.id).as_deref() == Some(key.as_str())
                        })
                });

            if all_list {
                tx.select_all_text(key);

                return true;
            }
        }

        if let [piece] = chosen
            && let Some(block) = self.blocks.iter().find(|block| block.id == piece.block)
        {
            let read = markdown::block_read(block.kind, &block.edit.text, &kit);
            let range = read.shown_range(piece.from..piece.to);

            if range.start < range.end {
                tx.select_text(format!("read-{}", block.id), range);

                return true;
            }
        }

        false
    }

    pub(super) fn block_digest(block: &LiveBlock) -> String {
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            block.id,
            block.kind.name(),
            block.raw_kind,
            block.edit.text,
            block.region,
            block.owner,
            block.alt
        )
    }

    pub(super) fn committed_digest(blocks: &[LiveBlock]) -> Vec<String> {
        blocks
            .iter()
            .filter(|block| !block.edit.text.trim().is_empty())
            .map(Self::block_digest)
            .collect()
    }

    pub(super) fn refresh_restored_marks(&mut self) {
        if self.restored_marks.is_empty() {
            return;
        }

        let kit = crate::theme::kit(true);
        let paths: Vec<String> = self
            .restored_marks
            .iter()
            .map(|mark| mark.path().to_string())
            .collect();
        let mut next = Vec::new();

        for (index, piece) in self.chosen.iter().enumerate() {
            let key = format!("read-{}", piece.block);
            let Some(path) = paths
                .iter()
                .find(|path| path.split('/').any(|segment| segment == key))
                .or_else(|| paths.get(index))
                .cloned()
            else {
                continue;
            };
            let Some(block) = self.blocks.iter().find(|block| block.id == piece.block) else {
                continue;
            };
            let read = markdown::block_read(block.kind, &block.edit.text, &kit);
            let range = read.shown_range(piece.from..piece.to);
            let Some(text) = read.shown.get(range.clone()) else {
                continue;
            };

            next.push(rune::TextMark::new(path, range, text.to_string()));
        }

        self.restored_marks = next;
    }

    pub(super) fn restore_snapshot(&mut self, snapshot: DocumentSnapshot, tx: &mut rune::Tx) {
        self.blocks = snapshot.blocks;
        self.linking = None;
        self.menu_closed = false;
        self.menu_ready = false;
        self.menu_spot.set(None);

        for block in &mut self.blocks {
            block.edit.focused = false;
        }

        if !snapshot.chosen.is_empty() {
            self.chosen = snapshot.chosen.clone();
            self.selection_marks = snapshot.marks.clone();
            self.selection_text = snapshot.text.clone();
            self.restored_marks.clear();
            self.restored_text.clear();
            self.focused_block = None;
            self.pending_focus = None;
            tx.blur();

            if !self.restore_selection(&snapshot.chosen, tx) {
                self.restored_marks = snapshot.marks;
                self.restored_text = snapshot.text;
            }

            self.menu_seen = (String::new(), 0, 0, String::new());

            return;
        }

        self.chosen.clear();
        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();

        let target = snapshot
            .focus
            .filter(|(id, _)| self.blocks.iter().any(|block| &block.id == id))
            .or_else(|| {
                self.blocks
                    .first()
                    .map(|block| (block.id.clone(), block.edit.focus))
            });

        match target {
            Some((id, _)) => {
                self.focused_block = Some(id.clone());
                self.pending_focus = Some(id.clone());
                self.only_block_focus(&id);
            }
            None => {
                self.focused_block = None;
                self.pending_focus = None;
            }
        }

        self.menu_seen = self.selection_signature();
        tx.clear_text_selection();
    }

    /// Undoes the newest recorded change, putting back its words, blocks, caret and selection.
    pub fn undo_document(&mut self, tx: &mut rune::Tx) -> bool {
        let Some(step) = self.history_undo.pop() else {
            return false;
        };

        self.restore_snapshot(step.before.clone(), tx);
        self.history_tracked = Some(step.before.clone());
        self.pending_typing = None;
        self.history_redo.push(step);

        true
    }

    /// Redoes the newest undone change.
    pub fn redo_document(&mut self, tx: &mut rune::Tx) -> bool {
        let Some(step) = self.history_redo.pop() else {
            return false;
        };

        self.restore_snapshot(step.after.clone(), tx);
        self.history_tracked = Some(step.after.clone());
        self.pending_typing = None;
        self.history_undo.push(step);

        true
    }
}
