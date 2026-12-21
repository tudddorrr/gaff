use super::*;

impl Screen {
    // Ports change when the server restarts, so the sync task owns the retry loop.
    pub fn connect(&mut self) {
        if let Some(previous) = self.session.take() {
            previous.abort();
        }

        let Some(document) = self.open.clone() else {
            self.replica = None;
            self.blocks.clear();
            self.history_undo.clear();
            self.history_redo.clear();
            self.history_tracked = None;
            self.pending_typing = None;
            self.selection_marks.clear();
            self.selection_text.clear();
            self.restored_marks.clear();
            self.restored_text.clear();
            self.focused_block = None;
            self.pending_focus = None;
            self.chosen.clear();
            self.synced = Vec::new();
            self.chat.clear();
            self.live = Live::Idle;
            self.peers.clear();
            self.run_until = None;
            self.status_shown = None;
            self.status_queue.clear();
            self.status_prev = None;
            self.status_roll = 1.0;
            self.agent_mark = None;
            self.agent_bar_view = None;
            self.claims.clear();
            self.announced = None;
            self.title = TextEdit::default();
            self.title_name.clear();
            self.title_sent = None;

            return;
        };

        let Some(user) = self.user.clone() else {
            return;
        };
        let session = Sync::open(
            self.start.server.clone(),
            &self.start.data_dir,
            document,
            &user,
            self.waker.clone(),
        );
        let replica = session.replica();

        self.synced = replica.blocks();
        self.blocks = self.synced.iter().map(LiveBlock::from_stored).collect();
        self.history_undo.clear();
        self.history_redo.clear();
        self.history_tracked = None;
        self.pending_typing = None;
        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
        }

        self.stripped = false;
        self.chosen.clear();
        self.linking = None;
        self.link_hover = None;
        self.link_over = false;
        self.link_pop_over = false;
        self.link_pop_close = None;
        self.link_hold = false;
        self.trigger_hover = false;
        self.list_hover = false;
        self.block_list_close = None;
        self.focused_block = self.blocks.first().map(|block| block.id.clone());
        self.pending_focus = self.focused_block.clone();
        self.chat = replica.chat();
        self.live = replica.live();
        self.peers = replica.peers();
        self.run_until = replica.run_until();
        self.claims = replica.claims();
        self.status_shown = None;
        self.status_queue.clear();
        self.status_prev = None;
        self.status_roll = 1.0;
        self.agent_mark = None;
        self.agent_bar_view = None;
        self.announced = None;
        self.title_name = self
            .open
            .clone()
            .and_then(|id| self.name_of(&Row::Document(id)))
            .unwrap_or_default();
        self.title_sent = None;
        self.title = TextEdit::new(&self.title_name);
        self.history_tracked = Some(self.document_snapshot());
        self.replica = Some(Arc::clone(&replica));
        self.session = Some(sync::runtime().spawn(async move {
            let _ = session.run().await;
        }));
    }

    /// Takes what the room holds now, and says how the socket stands. The room writes into its
    /// replica from another thread, so the window reads it here, once a frame.
    pub fn take_room(&mut self, replica: &Replica) -> bool {
        let live = replica.live();
        let changed = live != self.live;

        self.live = live;

        changed | self.caught_up(replica)
    }

    /// Takes what the room holds now, leaving the caret where the person had it.
    pub(super) fn caught_up(&mut self, replica: &Replica) -> bool {
        let stored = replica.blocks();
        let mut changed = false;

        if stored != self.synced {
            let focused = self.focused_block.clone();
            let focused_at = focused
                .as_ref()
                .and_then(|id| self.blocks.iter().position(|block| &block.id == id));
            let mut next_blocks: Vec<LiveBlock> = Vec::with_capacity(stored.len() + 1);

            for want in &stored {
                match self.blocks.iter().find(|block| block.id == want.id) {
                    Some(old) => {
                        let mut block = old.clone();

                        block.kind = Block::from_name(&want.kind).unwrap_or(Block::Text);
                        block.raw_kind = match Block::from_name(&want.kind) {
                            Some(_) => None,
                            None => Some(want.kind.clone()),
                        };
                        block.region = want.region.clone();
                        block.owner = want.owner.clone();
                        block.alt = want.alt.clone();

                        if block.edit.text != want.text {
                            let held = block.edit.focus;

                            block.edit.replace_text(want.text.clone());
                            block.edit.set_caret(held.min(want.text.len()));
                        }

                        next_blocks.push(block);
                    }
                    None => next_blocks.push(LiveBlock::from_stored(want)),
                }
            }

            // The block the caret stands in may hold no words yet, so the room has never held it.
            // It stays, at the place it stood. The placeholder a fresh connection starts with is
            // no such block: the room's blocks take its place.
            if !self.synced.is_empty()
                && let Some(id) = &focused
                && !stored.iter().any(|block| &block.id == id)
                && let Some(old) = self.blocks.iter().find(|block| &block.id == id).cloned()
                && old.edit.text.trim().is_empty()
            {
                let at = focused_at
                    .unwrap_or(next_blocks.len())
                    .min(next_blocks.len());

                next_blocks.insert(at, old);
            }

            if next_blocks.is_empty() {
                let fresh = self.fresh_block();

                next_blocks.push(fresh);
            }

            self.blocks = next_blocks;
            self.synced = stored;
            changed = true;

            // The heading that repeats the document's own name comes off the top once, because
            // the title now says it. A sync that lands in parts decides only once the first block
            // is settled, or the heading arrives before the line under it and the check is spent.
            if !self.stripped && !self.blocks.is_empty() && !self.title_name.trim().is_empty() {
                let first = &self.blocks[0];
                let repeats = first.kind.name().starts_with("heading")
                    && first.edit.text.trim() == self.title_name.trim();

                if repeats {
                    let removed = self.blocks.remove(0);
                    let next = match self.blocks.first() {
                        Some(block) => block.id.clone(),
                        None => {
                            let fresh = self.fresh_block();
                            let id = fresh.id.clone();

                            self.blocks.push(fresh);

                            id
                        }
                    };

                    if self.focused_block.as_deref() == Some(removed.id.as_str()) {
                        self.focused_block = Some(next.clone());
                    }

                    if self.pending_focus.as_deref() == Some(removed.id.as_str()) {
                        self.pending_focus = Some(next.clone());
                    }

                    self.stripped = true;
                    changed = true;
                } else {
                    self.stripped = true;
                }
            }

            // A focused block the room does not hold, or one the strip took away, hands the
            // keyboard to the first block that is left.
            let present =
                |blocks: &[LiveBlock], id: &str| blocks.iter().any(|block| block.id == id);

            if let Some(id) = self.focused_block.clone()
                && !present(&self.blocks, &id)
            {
                let next = self.blocks.first().map(|block| block.id.clone());

                self.focused_block = next;
                self.pending_focus = self.focused_block.clone();
            } else if let Some(id) = self.pending_focus.clone()
                && !present(&self.blocks, &id)
            {
                self.pending_focus = self.focused_block.clone();
            }
        }

        let chat = replica.chat();

        if chat != self.chat {
            self.chat = chat;
            changed = true;
        }

        let peers = replica.peers();

        if peers != self.peers {
            self.peers = peers;
            changed = true;
        }

        let run_until = replica.run_until();

        if run_until != self.run_until {
            self.run_until = run_until;
            changed = true;
        }

        let claims = replica.claims();

        if claims != self.claims {
            self.claims = claims;
            changed = true;
        }

        changed
    }

    /// Tells the room what the pane holds, as one small change. A block with no words is not told:
    /// it exists only while the caret is in it.
    pub fn pushed(&mut self) -> bool {
        let Some(replica) = self.replica.clone() else {
            return false;
        };

        let next = self.committed();

        if next == self.synced {
            return false;
        }

        replica.set_blocks(&next);
        self.synced = next;

        true
    }

    /// The blocks as the room holds them: every block that holds words.
    pub fn committed(&self) -> Vec<StoredBlock> {
        self.blocks
            .iter()
            .filter(|block| !block.edit.text.trim().is_empty())
            .map(LiveBlock::stored)
            .collect()
    }

    /// Keeps the block kinds honest: a mark typed at the head of a block's text turns it into that
    /// block, and an empty block the caret does not stand in leaves the pane, so an empty block
    /// exists only while the caret is in it.
    pub fn settle_blocks(&mut self) -> bool {
        let mut changed = false;

        // A heading with no words holds one space, concealed, so its line measures at the
        // heading's size. The space comes off when a word lands after it.
        if let Some(focused) = self.focused_block.clone()
            && let Some(index) = self.blocks.iter().position(|block| block.id == focused)
        {
            let block = &mut self.blocks[index];
            let text = block.edit.text.clone();

            if block.kind.name().starts_with("heading") && text.is_empty() {
                let caret = block.edit.focus;

                block.edit.amend_text(" ");
                block.edit.set_caret(caret.max(1));
                changed = true;
            } else if block.kind.name().starts_with("heading")
                && text.starts_with(' ')
                && text.len() > 1
                && !text[1..].trim().is_empty()
            {
                let caret = block.edit.focus.saturating_sub(1);

                block.edit.amend_text(text[1..].to_string());
                block.edit.set_caret(caret);
                changed = true;
            }
        }

        if let Some(focused) = self.focused_block.clone()
            && let Some(index) = self.blocks.iter().position(|block| block.id == focused)
        {
            let (kind, text, caret, selection) = {
                let block = &self.blocks[index];

                (
                    block.kind,
                    block.edit.text.clone(),
                    block.edit.focus,
                    block.edit.anchor == block.edit.focus,
                )
            };

            if selection
                && let Some((next_kind, rest, stripped)) = markdown::remark_block(kind, &text)
            {
                let block = &mut self.blocks[index];

                block.kind = next_kind;
                block.raw_kind = None;
                block.edit.amend_text(rest);
                block.edit.set_caret(caret.saturating_sub(stripped));
                changed = true;
            }
        }

        let focused = self.focused_block.clone();
        let before = self.blocks.len();

        // An empty block exists only while the caret stands in it; a document keeps one empty
        // block to stand on when it has nothing else.
        self.blocks.retain(|block| {
            focused.as_deref() == Some(block.id.as_str()) || !block.edit.text.trim().is_empty()
        });

        if self.blocks.len() != before {
            changed = true;
        }

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
            changed = true;
        }

        changed
    }
}
