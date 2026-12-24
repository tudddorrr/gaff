use super::*;

impl Screen {
    /// The element key of the list the block sits in, when it sits in one.
    pub fn list_key(&self, id: &str) -> Option<String> {
        let (start, _) = self.list_span(id)?;

        Some(format!("list-{}", self.blocks[start].id))
    }

    // The range of list items the block's list covers: its siblings at the same depth and every
    // deeper item between them, stopping at a shallower item or another kind at the same level.
    fn list_span(&self, id: &str) -> Option<(usize, usize)> {
        let index = self.blocks.iter().position(|block| block.id == id)?;
        let block = &self.blocks[index];
        let depth = block.depth;
        let family = block.kind.list_family()?;
        let mut start = index;

        while start > 0 {
            let prev = &self.blocks[start - 1];
            let Some(prev_family) = prev.kind.list_family() else {
                break;
            };

            if prev.depth < depth {
                break;
            }

            if prev.depth == depth {
                if prev_family != family {
                    break;
                }

                start -= 1;
                continue;
            }

            // Deeper items in front belong to the item at this depth before them, so that item
            // decides whether the run joins this list.
            let mut first = start - 1;

            while first > 0
                && self.blocks[first - 1].kind.list_family().is_some()
                && self.blocks[first - 1].depth > depth
            {
                first -= 1;
            }

            if first == 0 {
                break;
            }

            let before = &self.blocks[first - 1];
            let Some(before_family) = before.kind.list_family() else {
                break;
            };

            if before.depth < depth || (before.depth == depth && before_family != family) {
                break;
            }

            start = first - 1;
        }

        let mut end = index + 1;

        while end < self.blocks.len() {
            let next = &self.blocks[end];
            let Some(next_family) = next.kind.list_family() else {
                break;
            };

            if next.depth < depth || (next.depth == depth && next_family != family) {
                break;
            }

            end += 1;
        }

        Some((start, end))
    }

    /// Whether the block is the only item of its list.
    pub fn list_single(&self, id: &str) -> bool {
        self.list_span(id)
            .is_some_and(|(start, end)| end - start == 1)
    }

    // Shifts a list item and its deeper items by one level, refusing if any would leave 0..=MAX.
    fn shift_list_depth(&mut self, index: usize, delta: i8) -> bool {
        let Some(block) = self.blocks.get(index) else {
            return false;
        };

        if block.kind.list_family().is_none() {
            return false;
        }

        let base = block.depth;
        let mut end = index + 1;

        while end < self.blocks.len() {
            let next = &self.blocks[end];

            if next.kind.list_family().is_none() || next.depth <= base {
                break;
            }

            end += 1;
        }

        for block in &self.blocks[index..end] {
            let depth = block.depth as i16 + delta as i16;

            if !(0..=MAX_LIST_DEPTH as i16).contains(&depth) {
                return false;
            }
        }

        for block in &mut self.blocks[index..end] {
            block.depth = (block.depth as i16 + delta as i16) as u8;
        }

        true
    }

    /// Nests a list item one level under the item above it.
    pub fn indent_list(&mut self, id: &str) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };
        let block = &self.blocks[index];

        if block.kind.list_family().is_none() || index == 0 || block.depth >= MAX_LIST_DEPTH {
            return false;
        }

        let prev = &self.blocks[index - 1];

        if prev.kind.list_family().is_none() {
            return false;
        }

        let limit = prev.depth.saturating_add(1).min(MAX_LIST_DEPTH);

        if block.depth >= limit {
            return false;
        }

        self.shift_list_depth(index, 1)
    }

    /// Moves a nested list item one level out, with its deeper items staying under it.
    pub fn outdent_list(&mut self, id: &str) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };

        if self.blocks[index].kind.list_family().is_none() || self.blocks[index].depth == 0 {
            return false;
        }

        self.shift_list_depth(index, -1)
    }

    /// Shifts every list item a cross-block selection touches by one level, carrying the nested
    /// items under each. Answers None when the selection touches no list item.
    pub fn shift_selected_lists(&mut self, delta: i8) -> Option<bool> {
        let selected = self.selected_blocks();
        let mut indices: Vec<usize> = selected
            .iter()
            .filter_map(|id| {
                self.blocks
                    .iter()
                    .position(|block| &block.id == id && block.kind.is_list())
            })
            .collect();

        if indices.is_empty() {
            return None;
        }

        indices.sort_unstable();
        indices.dedup();

        let mut affected = vec![false; self.blocks.len()];

        for index in indices {
            if affected[index] {
                continue;
            }

            let block = &self.blocks[index];

            match delta {
                1 => {
                    if index == 0 {
                        return Some(false);
                    }

                    let prev = &self.blocks[index - 1];

                    if prev.kind.list_family().is_none() {
                        return Some(false);
                    }

                    let limit = prev.depth.saturating_add(1).min(MAX_LIST_DEPTH);

                    if block.depth >= limit || block.depth >= MAX_LIST_DEPTH {
                        return Some(false);
                    }
                }
                -1 => {
                    if block.depth == 0 {
                        return Some(false);
                    }
                }
                _ => return Some(false),
            }

            let base = block.depth;
            let mut at = index;

            while at < self.blocks.len() {
                let next = &self.blocks[at];

                if at != index && (!next.kind.is_list() || next.depth <= base) {
                    break;
                }

                affected[at] = true;
                at += 1;
            }
        }

        for (at, flag) in affected.iter().enumerate() {
            if !*flag {
                continue;
            }

            let depth = self.blocks[at].depth as i16 + delta as i16;

            if !(0..=MAX_LIST_DEPTH as i16).contains(&depth) {
                return Some(false);
            }
        }

        let mut changed = false;

        for (at, flag) in affected.iter().enumerate() {
            if !*flag {
                continue;
            }

            let depth = (self.blocks[at].depth as i16 + delta as i16) as u8;

            if self.blocks[at].depth != depth {
                self.blocks[at].depth = depth;
                changed = true;
            }
        }

        Some(changed)
    }

    /// Asks the next frame to show the selection the shifts kept, when the layout still has a
    /// text key for it.
    pub fn restore_chosen_selection(&self, tx: &mut rune::Tx) -> bool {
        !self.chosen.is_empty() && self.restore_selection(&self.chosen.clone(), tx)
    }

    /// Enter on an empty list item: a nested item outdents one level, and a top item leaves the
    /// list as a text line.
    pub fn enter_list_break(&mut self, id: &str) -> bool {
        let Some(index) = self.blocks.iter().position(|block| block.id == id) else {
            return false;
        };
        let block = &self.blocks[index];

        if block.kind.list_family().is_none()
            || block.edit.anchor != block.edit.focus
            || !block.edit.text.trim().is_empty()
        {
            return false;
        }

        if block.depth > 0 {
            return self.shift_list_depth(index, -1);
        }

        let block = &mut self.blocks[index];

        block.kind = Block::Text;
        block.raw_kind = None;
        block.depth = 0;
        block.edit.amend_text(String::new());
        block.edit.set_caret(0);

        true
    }

    /// Flips a task item between done and open.
    pub fn toggle_task(&mut self, id: &str) {
        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id)
            && let Block::Task(checked) = block.kind
        {
            block.kind = Block::Task(!checked);
            block.raw_kind = None;
        }
    }
}
