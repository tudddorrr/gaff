use super::*;

// How long a hovered link's popover stays after the pointer leaves the link, so it can be reached.
const LINK_HOVER_HOLD: Duration = Duration::from_millis(140);

fn looks_like_address(query: &str) -> bool {
    let query = query.trim();

    query.contains("://") || query.to_ascii_lowercase().starts_with("mailto:")
}

// The words inside the markdown link at `a..b`, which spans `[words](address)`.
fn link_words(text: &str, a: usize, b: usize) -> Option<String> {
    let inside = text.get(a..b)?.strip_prefix('[')?;
    let close = inside.find("](")?;

    Some(inside[..close].to_string())
}

impl Screen {
    /// Notes the pointer resting on a link, which opens its address popover.
    pub fn hover_link(&mut self, link: HoveredLink) {
        if self.linking.is_some() {
            return;
        }

        self.link_hover = Some(link);
        self.link_over = true;
        self.link_pop_close = None;
    }

    /// Notes the pointer leaving the link whose words belong to `block`.
    pub fn leave_link(&mut self, block: &str) {
        if self
            .link_hover
            .as_ref()
            .is_some_and(|hover| hover.block == block)
        {
            self.link_over = false;
        }
    }

    /// Notes the pointer over the link address popover.
    pub fn set_link_pop_hover(&mut self, inside: bool) {
        self.link_pop_over = inside;

        if inside {
            self.link_pop_close = None;
        }
    }

    /// Hides the link popover once neither the link nor the popover is hovered.
    pub fn settle_link_popover(&mut self, seconds: f64, tx: &mut rune::Tx) -> bool {
        if self.link_hover.is_none() {
            self.link_pop_close = None;
            self.link_pop_over = false;

            return false;
        }

        if self.linking.is_some() {
            self.link_hover = None;
            self.link_over = false;
            self.link_pop_over = false;
            self.link_pop_close = None;

            return true;
        }

        if self.link_over || self.link_pop_over {
            self.link_pop_close = None;

            return false;
        }

        match self.link_pop_close {
            Some(at) if seconds >= at => {
                self.link_hover = None;
                self.link_pop_over = false;
                self.link_pop_close = None;

                true
            }
            Some(at) => {
                tx.wake_after(Duration::from_secs_f64((at - seconds).max(0.0)));

                false
            }
            None => {
                self.link_pop_close = Some(seconds + LINK_HOVER_HOLD.as_secs_f64());
                tx.wake_after(LINK_HOVER_HOLD);

                false
            }
        }
    }

    /// Takes the link off the words the pointer rests on, keeping its label.
    pub fn delete_hovered_link(&mut self) -> bool {
        let Some(hover) = self.link_hover.take() else {
            return false;
        };

        self.link_over = false;
        self.link_pop_over = false;
        self.link_pop_close = None;

        let Some(block) = self.blocks.iter_mut().find(|block| block.id == hover.block) else {
            return false;
        };
        let text = block.edit.text.clone();
        let len = text.len();
        let (a, b) = (hover.raw.start.min(len), hover.raw.end.min(len));

        if a >= b {
            return false;
        }

        let Some(label) = link_words(&text, a, b) else {
            return false;
        };

        let mut next = String::with_capacity(len - (b - a) + label.len());

        next.push_str(&text[..a]);
        next.push_str(&label);
        next.push_str(&text[b..]);
        block.edit.amend_text(next);

        let len = block.edit.text.len();
        let (anchor, focus) = (block.edit.anchor.min(len), block.edit.focus.min(len));

        block.edit.set_selection(anchor, focus);
        self.chosen.clear();
        self.menu_closed = true;
        self.menu_seen = self.selection_signature();

        true
    }

    /// Opens the link prompt for the link the pointer rests on.
    pub fn edit_hovered_link(&mut self) -> bool {
        let Some(hover) = self.link_hover.take() else {
            return false;
        };

        self.link_over = false;
        self.link_pop_over = false;
        self.link_pop_close = None;
        self.chosen.clear();
        self.pending_focus = None;
        self.focused_block = None;
        self.menu_closed = true;

        let (url, pick, pin) = self.link_prompt_value(&hover.url);
        let seen = url.text.clone();
        let words = self
            .blocks
            .iter()
            .find(|block| block.id == hover.block)
            .and_then(|block| link_words(&block.edit.text, hover.raw.start, hover.raw.end))
            .map(|words| LinkWords {
                text: TextEdit::new(&words),
                hint: Some(words),
            });

        self.linking = Some(Linking {
            url,
            words,
            pieces: vec![Chosen {
                block: hover.block,
                from: hover.raw.start,
                to: hover.raw.end,
            }],
            anchor: Some((hover.rect[0], hover.rect[1], hover.rect[1] + hover.rect[3])),
            back: None,
            pick,
            seen,
            pin,
        });

        true
    }

    /// Whether the next selection clear is the one left over from closing the link prompt.
    pub fn take_link_hold(&mut self) -> bool {
        std::mem::take(&mut self.link_hold)
    }

    /// Opens the link prompt for the words the selection covers.
    pub fn start_link(&mut self, anchor: Option<(f32, f32, f32)>) -> bool {
        let pieces = match self.chosen.is_empty() {
            true => {
                let Some(id) = self.focused_block.clone() else {
                    return false;
                };

                if let Some(edit) = self.table_edit.as_ref().filter(|edit| edit.block == id) {
                    let (a, b) = (
                        edit.edit.anchor.min(edit.edit.focus),
                        edit.edit.anchor.max(edit.edit.focus),
                    );

                    if a == b {
                        return false;
                    }

                    let Some((from, to)) = self.table_block_range(&id, edit.row, edit.col, a, b)
                    else {
                        return false;
                    };

                    vec![Chosen {
                        block: id,
                        from,
                        to,
                    }]
                } else {
                    let Some(block) = self.focused() else {
                        return false;
                    };
                    let (a, b) = (
                        block.edit.anchor.min(block.edit.focus),
                        block.edit.anchor.max(block.edit.focus),
                    );

                    if a == b {
                        return false;
                    }

                    vec![Chosen {
                        block: id,
                        from: a,
                        to: b,
                    }]
                }
            }
            false => self.chosen.clone(),
        };

        let back = match self.chosen.is_empty() {
            true => pieces
                .first()
                .map(|piece| (piece.block.clone(), piece.from, piece.to)),
            false => None,
        };
        let mut url = TextEdit::default();

        // The menu keeps drawing the selection it opened from while the prompt holds the keyboard.
        self.chosen = pieces.clone();

        // Words that already are a link's label give the prompt that link to edit.
        let mut labels: Vec<Option<String>> = Vec::with_capacity(pieces.len());
        let pieces: Vec<Chosen> = pieces
            .into_iter()
            .map(|mut piece| {
                let label = self
                    .blocks
                    .iter()
                    .find(|block| block.id == piece.block)
                    .and_then(|block| {
                        Self::link_at(&block.edit.text, piece.from, piece.to).map(
                            |(from, to, at)| {
                                let label = block.edit.text[piece.from..piece.to].to_string();

                                piece.from = from;
                                piece.to = to;

                                if url.text.is_empty() {
                                    url = TextEdit::new(at);
                                }

                                label
                            },
                        )
                    });

                labels.push(label);

                piece
            })
            .collect();
        let (url, pick, pin) = self.link_prompt_value(&url.text);
        let seen = url.text.clone();
        // One text serves every link the selection touches, so a selection of plain words across
        // blocks keeps each block's own words instead.
        let (initial, hint) = match pieces.len() {
            1 => {
                let words = labels[0].clone().or_else(|| {
                    let block = self
                        .blocks
                        .iter()
                        .find(|block| block.id == pieces[0].block)?;
                    let len = block.edit.text.len();
                    let (a, b) = (pieces[0].from.min(len), pieces[0].to.min(len));

                    (a < b).then(|| block.edit.text[a..b].to_string())
                });

                (words.clone(), words)
            }
            // Every piece is a link, so one typed text reaches them all; an empty field keeps each
            // link's own words.
            _ if labels.iter().all(Option::is_some) => (Some(String::new()), None),
            _ => (None, None),
        };
        let words = initial.map(|initial| LinkWords {
            text: TextEdit::new(&initial),
            hint,
        });

        self.linking = Some(Linking {
            url,
            words,
            pieces,
            anchor,
            back,
            pick,
            seen,
            pin,
        });
        self.pending_focus = None;
        self.focused_block = None;

        true
    }

    pub(super) fn link_picker(
        &self,
        query: &str,
        pin: Option<&DocumentId>,
    ) -> (Vec<DocumentHit>, Option<usize>) {
        let matches = self.documents_matching(query);
        let target = pin.and_then(|id| matches.iter().position(|hit| &hit.id == id));

        match target {
            Some(index) if index >= crate::theme::HITS => {
                let mut shown: Vec<DocumentHit> = matches[..crate::theme::HITS - 1].to_vec();

                shown.push(matches[index].clone());
                let at = shown.len() - 1;

                (shown, Some(at))
            }
            Some(index) => (
                matches.into_iter().take(crate::theme::HITS).collect(),
                Some(index),
            ),
            None => (matches.into_iter().take(crate::theme::HITS).collect(), None),
        }
    }

    fn link_prompt_value(&self, address: &str) -> (TextEdit, usize, Option<DocumentId>) {
        let Some(id) = crate::document_link::target(address) else {
            return (TextEdit::new(address), 0, None);
        };
        let Some(title) = self
            .documents
            .iter()
            .find(|document| document.id == id)
            .map(|document| document.title.clone())
        else {
            return (TextEdit::new(address), 0, None);
        };
        let (_, pick) = self.link_picker(&title, Some(&id));
        let Some(pick) = pick else {
            return (TextEdit::new(address), 0, None);
        };

        (TextEdit::new(&title), pick, Some(id))
    }

    /// Whether the link prompt's text searches documents instead of holding an address.
    pub fn link_searches_documents(&self) -> bool {
        self.linking
            .as_ref()
            .is_some_and(|linking| !looks_like_address(&linking.url.text))
    }

    /// The documents the link prompt lists, in the tree's order.
    pub fn link_hits(&self) -> Vec<DocumentHit> {
        match self.linking.as_ref() {
            Some(linking) if !looks_like_address(&linking.url.text) => {
                self.link_picker(&linking.url.text, linking.pin.as_ref()).0
            }
            _ => Vec::new(),
        }
    }

    /// Moves the document picker's highlight by one row, stopping at both ends.
    pub fn link_step(&mut self, by: isize) {
        let count = self.link_hits().len();

        if count == 0 {
            return;
        }

        if let Some(linking) = self.linking.as_mut() {
            let at = linking.pick as isize + by;

            linking.pick = at.clamp(0, count as isize - 1) as usize;
        }
    }

    /// Applies the highlighted document, or the typed address when no document matches.
    pub fn apply_link_choice(&mut self) {
        let chosen = {
            let hits = self.link_hits();

            self.linking.as_ref().and_then(|linking| {
                let at = linking.pick.min(hits.len().saturating_sub(1));

                hits.get(at).map(|hit| hit.id.clone())
            })
        };

        match chosen {
            Some(id) => self.pick_link_document(&id),
            None => self.apply_link(),
        }
    }

    /// Writes a link to the chosen document around the selection.
    pub fn pick_link_document(&mut self, id: &DocumentId) {
        if let Some(linking) = self.linking.as_mut() {
            linking.url = TextEdit::new(crate::document_link::address(id));
        }

        self.apply_link();
    }

    /// Says that a pressed document link has no document on this device.
    pub fn show_missing_document(&mut self) {
        self.notice = Some(Notice::failure(
            Where::Document,
            text::text(Message::MissingDocumentNotice).into_owned(),
            None,
        ));
    }

    /// Gives the linked words their address; an empty address leaves them as they were.
    pub fn apply_link(&mut self) {
        let Some(linking) = self.linking.take() else {
            return;
        };
        let url = linking.url.text.trim().to_string();

        if url.is_empty() {
            self.drop_link_prompt(linking);

            return;
        }

        let typed = linking
            .words
            .as_ref()
            .map(|words| words.text.text.trim().to_string())
            .filter(|words| !words.is_empty());
        let mut back = None;

        for piece in linking.pieces.iter().rev() {
            let Some(block) = self.blocks.iter_mut().find(|block| block.id == piece.block) else {
                continue;
            };
            let len = block.edit.text.len();
            let (a, b) = (piece.from.min(len), piece.to.min(len));

            if a >= b {
                continue;
            }

            let text = block.edit.text.clone();
            let mut next = String::with_capacity(text.len() + url.len() + 4);
            // A piece that is already a whole link keeps its label and takes the new address.
            let label = match typed {
                Some(ref words) => words.clone(),
                None => link_words(&text, a, b).unwrap_or_else(|| text[a..b].to_string()),
            };

            next.push_str(&text[..a]);
            next.push('[');
            next.push_str(&label);
            next.push_str("](");
            next.push_str(&url);
            next.push(')');
            next.push_str(&text[b..]);
            block.edit.amend_text(next);
            block.edit.set_selection(a + 1, a + 1 + label.len());

            if linking
                .back
                .as_ref()
                .is_some_and(|(id, ..)| id == &piece.block)
            {
                back = Some(piece.block.clone());
            }
        }

        self.chosen.clear();
        self.restored_marks.clear();
        self.restored_text.clear();
        self.reconcile_table_edit();

        if let Some(id) = back {
            self.focused_block = Some(id.clone());
            self.pending_focus = Some(id);
        }

        self.menu_closed = true;
        self.menu_seen = self.selection_signature();
    }

    /// Closes the link prompt without touching the words and leaves the formatting menu open.
    pub fn cancel_link(&mut self) {
        let Some(linking) = self.linking.take() else {
            return;
        };

        self.drop_link_prompt(linking);
    }

    // The prompt goes and the formatting menu stays.
    pub(super) fn drop_link_prompt(&mut self, linking: Linking) {
        if let Some((id, a, b)) = linking.back {
            let table = self
                .blocks
                .iter()
                .any(|block| block.id == id && block.kind == Block::Table);

            if table {
                self.select_table_raw(&id, a, b);
            } else if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) {
                let len = block.edit.text.len();

                block.edit.set_selection(a.min(len), b.min(len));
            }

            self.chosen.clear();
            self.focused_block = Some(id.clone());
            self.pending_focus = Some(id);
        } else {
            self.link_hold = true;
        }

        self.menu_seen = self.selection_signature();
    }
}
