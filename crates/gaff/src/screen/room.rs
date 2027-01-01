use super::*;

impl Screen {
    fn reset_room(&mut self) {
        self.replica = None;
        self.synced.clear();
        self.room_loaded = false;
        self.blocks.clear();
        self.history_undo.clear();
        self.history_redo.clear();
        self.history_tracked = None;
        self.pending_typing = None;
        self.selection_marks.clear();
        self.selection_text.clear();
        self.restored_marks.clear();
        self.restored_text.clear();
        self.stripped = false;
        self.chosen.clear();
        self.photo_link = None;
        self.photo_caption = None;
        self.photo_empty.clear();
        self.photo_focus = None;
        self.selected_photo = None;
        self.photo_motion = false;
        self.photo_prev.clear();
        self.photo_scroll = None;
        self.photo_scroll_armed = false;
        self.photo_urls.clear();
        self.photo_drop = None;
        self.photo_resize = None;
        self.pending_uploads.clear();
        self.linking = None;
        self.link_hover = None;
        self.link_press = None;
        self.link_over = false;
        self.link_pop_over = false;
        self.link_pop_close = None;
        self.link_hold = false;
        self.trigger_hover = false;
        self.list_hover = false;
        self.block_list_close = None;
        self.menu_blocks = false;
        self.menu_closed = false;
        self.menu_ready = false;
        self.menu_spot.set(None);
        self.slash = None;
        self.code_language = None;
        self.code_title_block = None;
        self.code_title = TextEdit::default();
        self.find_open = false;
        self.find_query = TextEdit::default();
        self.find_replacement = TextEdit::default();
        self.find_replace_open = false;
        self.find_matches.clear();
        self.find_at = 0;
        self.focus_find = false;
        self.focus_find_replace = false;
        self.find_seen.clear();
        self.find_digest = 0;
        self.find_need_scroll = false;
        self.find_back = None;
        self.focused_block = None;
        self.pending_focus = None;
        self.pending_scroll = None;
        self.match_space = false;
        self.table_edit = None;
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
    }

    // Ports change when the server restarts, so the sync task owns the retry loop.
    pub fn connect(&mut self) {
        if let Some(previous) = self.session.take() {
            previous.abort();
        }

        self.reset_room();

        let Some(document) = self.open.clone() else {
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

        // A document always has a block that draws a field, and it takes no keyboard until a press.
        self.first_field_id();
        self.focused_block = None;
        self.pending_focus = None;
        self.table_edit = None;
        self.open_unfocused = true;
        self.chat = replica.chat();
        self.live = replica.live();
        self.peers = replica.peers();
        self.run_until = replica.run_until();
        self.claims = replica.claims();
        self.title_name = self
            .open
            .clone()
            .and_then(|id| self.name_of(&Row::Document(id)))
            .unwrap_or_default();
        self.title = TextEdit::new(&self.title_name);
        self.history_tracked = Some(self.document_snapshot());
        self.replica = Some(Arc::clone(&replica));
        self.session = Some(sync::runtime().spawn(async move {
            let error = session.run().await;

            eprintln!("gaff room stopped: {error}");
        }));
    }

    /// Takes what the room holds now and says how the socket stands.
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

        if replica.ready() {
            self.room_loaded = true;
        }

        if stored != self.synced {
            let mut next_blocks: Vec<LiveBlock> = Vec::with_capacity(stored.len() + 1);

            for want in &stored {
                match self.blocks.iter().find(|block| block.id == want.id) {
                    Some(old) => {
                        let mut block = old.clone();

                        block.apply_stored(want);
                        next_blocks.push(block);
                    }
                    None => next_blocks.push(LiveBlock::from_stored(want)),
                }
            }

            if next_blocks.is_empty() {
                let fresh = self.fresh_block();

                next_blocks.push(fresh);
            }

            self.blocks = next_blocks;
            self.synced = stored;
            changed = true;
            self.reconcile_table_edit();

            // The heading repeating the document's name comes off once after the first block settles.
            if !self.stripped && !self.blocks.is_empty() && !self.title_name.trim().is_empty() {
                let first = &self.blocks[0];
                let repeats = first.kind.name().starts_with("heading")
                    && first.edit.text.trim() == self.title_name.trim();

                if repeats {
                    let removed = self.blocks.remove(0);
                    let next = self.first_field_id();

                    if self.focused_block.as_deref() == Some(removed.id.as_str()) {
                        self.focused_block = Some(next.clone());
                    }

                    if self.pending_focus.as_deref() == Some(removed.id.as_str()) {
                        self.pending_focus = Some(next);
                    }

                    self.stripped = true;
                    changed = true;
                } else {
                    self.stripped = true;
                }
            }

            // A focus the room no longer holds, or a block that stops drawing a field, hands
            // the keyboard to the first block that draws one.
            let focused = |blocks: &[LiveBlock], id: &str| {
                blocks
                    .iter()
                    .any(|block| block.id == id && block.kind.has_field())
            };

            if let Some(id) = self.focused_block.clone()
                && !focused(&self.blocks, &id)
            {
                let next = self.first_field_id();

                self.focused_block = Some(next.clone());
                self.pending_focus = Some(next);
            } else if let Some(id) = self.pending_focus.clone()
                && !focused(&self.blocks, &id)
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

        changed |= self.jump_to_match();

        changed
    }

    /// Tells the room what the pane holds, blank blocks included.
    pub fn pushed(&mut self) -> bool {
        let Some(replica) = self.replica.clone() else {
            return false;
        };

        let next = self.committed();

        if next == self.synced {
            return false;
        }

        // The blank block a window opens on waits for the room's own state, so a document that
        // already holds blocks never takes a second empty one in front.
        if !self.room_loaded && next.len() == 1 && next[0].text.trim().is_empty() {
            return false;
        }

        // A blank block made while the room looked empty must not replace blocks that arrived
        // before it left, as an agent write can land between the room state and the next frame.
        if self.synced.is_empty()
            && next.len() == 1
            && next[0].text.trim().is_empty()
            && replica
                .blocks()
                .iter()
                .any(|block| !block.text.trim().is_empty() || block.id != next[0].id)
        {
            return false;
        }

        replica.set_blocks(&next);
        self.synced = next;

        true
    }

    /// The blocks as the room holds them, in the order the pane shows them.
    pub fn committed(&self) -> Vec<StoredBlock> {
        self.blocks.iter().map(LiveBlock::stored).collect()
    }

    /// Turns a mark at a block's head into its block.
    pub fn settle_blocks(&mut self) -> bool {
        let mut changed = false;

        // A heading with no words holds one hidden space so its line measures at heading size.
        if let Some(focused) = self.focused_block.clone()
            && let Some(index) = self.blocks.iter().position(|block| block.id == focused)
        {
            let block = &mut self.blocks[index];
            let text = block.edit.text.clone();

            if LiveBlock::holds_heading_space(block.kind, &text) {
                let caret = block.edit.focus;

                block.edit.amend_text(" ");
                block.edit.set_caret(caret.max(1));
                changed = true;
            } else if LiveBlock::is_heading(block.kind)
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

                block.set_kind(next_kind);

                if !next_kind.is_list() {
                    block.depth = 0;
                }

                block.edit.amend_text(rest);
                block.edit.set_caret(caret.saturating_sub(stripped));

                if next_kind == Block::Divider {
                    self.focus_under_divider(index);
                }

                changed = true;
            }
        }

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();
            let id = fresh.id.clone();

            self.blocks.push(fresh);
            self.focused_block = Some(id.clone());
            self.pending_focus = Some(id);
            changed = true;
        }

        changed
    }
}
