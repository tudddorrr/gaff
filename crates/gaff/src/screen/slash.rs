use super::*;

impl Screen {
    /// Whether the slash menu opens in this block.
    pub fn slash_opens(&self, id: &str) -> bool {
        let Some(block) = self.blocks.iter().find(|block| block.id == id) else {
            return false;
        };

        if block.edit.anchor != block.edit.focus {
            return false;
        }

        match block.kind {
            Block::Code | Block::Table | Block::Image | Block::Video | Block::Divider => {
                return false;
            }
            _ => {}
        }

        let head = &block.edit.text[..block.edit.focus.min(block.edit.text.len())];

        head.trim().is_empty() || head.ends_with(' ')
    }

    /// Opens the slash menu in one block at its caret.
    pub fn open_slash(&mut self, id: &str) {
        let at = self
            .blocks
            .iter()
            .find(|block| block.id == id)
            .map_or(0, |block| block.edit.focus);

        self.slash = Some(Slash {
            block: id.to_string(),
            at,
            pick: 0,
            query: String::new(),
        });
    }

    /// What was typed after the slash, while the menu stands.
    pub fn slash_query(&self) -> &str {
        let Some(slash) = &self.slash else {
            return "";
        };
        let Some(block) = self.blocks.iter().find(|block| block.id == slash.block) else {
            return "";
        };
        let text = block.edit.text.as_str();
        let at = block.edit.focus.min(text.len());

        if at <= slash.at || slash.at >= text.len() {
            return "";
        }

        &text[slash.at + 1..at]
    }

    /// Moves the menu's pick by one row, wrapping at both ends.
    pub fn slash_step(&mut self, by: isize) {
        let Some(slash) = &self.slash else {
            return;
        };
        let count = crate::ui::blocks::hits(self.slash_query()).len();
        let block = slash.block.clone();
        let pick = slash.pick;

        if count == 0 {
            return;
        }

        let next = (pick as isize + by).rem_euclid(count as isize) as usize;

        self.slash = Some(Slash {
            block,
            at: slash.at,
            pick: next,
            query: slash.query.clone(),
        });
    }

    /// The row key of the block under the menu's pick, so an arrow that moves it keeps it in view.
    pub fn slash_pick_key(&self) -> Option<String> {
        let slash = self.slash.as_ref()?;
        let block = crate::ui::blocks::hits(self.slash_query())
            .get(slash.pick)
            .copied()?;

        Some(format!("pick-{}", block.name()))
    }

    /// Applies the block the menu has under the pointer, and takes the typed slash with it.
    pub fn slash_pick(&mut self) {
        let Some(slash) = &self.slash else {
            return;
        };
        let found = crate::ui::blocks::hits(self.slash_query());
        let pick = slash.pick.min(found.len().saturating_sub(1));

        if let Some(block) = found.get(pick).copied() {
            self.slash_take(block);
        }
    }

    /// Replaces the typed slash and its query with the block a person chose.
    pub fn slash_take(&mut self, block: Block) {
        let Some(slash) = self.slash.take() else {
            return;
        };
        let Some(index) = self.blocks.iter().position(|found| found.id == slash.block) else {
            return;
        };
        let block_now = &mut self.blocks[index];
        let caret = block_now.edit.focus.min(block_now.edit.text.len());

        if slash.at > caret || !block_now.edit.text[slash.at..].starts_with('/') {
            return;
        }

        let mut without = String::with_capacity(block_now.edit.text.len());

        without.push_str(&block_now.edit.text[..slash.at]);
        without.push_str(&block_now.edit.text[caret..]);

        if block == Block::Image {
            block_now.edit.amend_text(without);
            block_now.edit.set_caret(slash.at);

            let id = slash.block.clone();

            self.insert_empty_photo_near(Some(&id));

            return;
        }

        let table = (block == Block::Table).then(|| match without.trim().is_empty() {
            true => markdown::Table::starter(),
            false => markdown::Table::from_lines(&without),
        });

        block_now.edit.amend_text(without);
        block_now.set_kind(block);

        if let Some(table) = table {
            block_now.edit.amend_text(table.serialize());
            block_now.edit.set_caret(0);
            block_now.depth = 0;
            self.table_edit = None;

            if let Some(id) = self.focused_block.clone() {
                self.sync_table_focus(&id);
                self.pending_focus = Some(id);
            }

            return;
        }

        if !block.is_list() {
            block_now.depth = 0;
        }

        let divider = block == Block::Divider;

        if divider {
            block_now.edit.amend_text(String::new());
            block_now.edit.set_caret(0);
        } else {
            block_now.edit.set_caret(slash.at);
        }

        if divider {
            self.focus_under_divider(index);
        }
    }
}
