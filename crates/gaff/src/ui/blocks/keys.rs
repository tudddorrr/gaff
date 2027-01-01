use rune::{Key, KeyEvent};

use crate::keys;
use crate::screen::Screen;
use crate::ui::markdown::Block;

/// The keys a block's field takes before the field sees them: the slash menu's keys, a split at
/// Enter, joining at Backspace at a block's head, and movement between blocks at their edges.
pub fn on_key(s: &mut Screen, event: &KeyEvent, tx: &mut rune::Tx, id: &str) -> bool {
    if keys::undo(event) {
        if s.undo_document(tx) {
            tx.instant();
        }

        return true;
    }

    if keys::redo(event) {
        if s.redo_document(tx) {
            tx.instant();
        }

        return true;
    }

    if event.key == Key::Tab && !event.mods.cmd && !event.mods.ctrl && !event.mods.alt {
        let index = s.blocks.iter().position(|block| block.id == id);
        let kind = index.map(|index| s.blocks[index].kind);

        match kind {
            Some(kind) if kind.is_list() => {
                let changed = match event.mods.shift {
                    true => s.outdent_list(id),
                    false => s.indent_list(id),
                };

                if changed {
                    tx.instant();
                }

                return true;
            }
            Some(Block::Code) if !index.is_some_and(|index| s.block_locked(index)) => {
                let changed = match event.mods.shift {
                    true => s.outdent_code(id),
                    false => s.indent_code(id),
                };

                if changed {
                    tx.instant();
                }

                return true;
            }
            _ => {}
        }
    }

    if event.is_command('a')
        && s.slash.is_none()
        && let Some(block) = s.focused()
        && block.id == id
    {
        let len = block.edit.text.len();
        let (from, to) = (
            block.edit.anchor.min(block.edit.focus),
            block.edit.anchor.max(block.edit.focus),
        );
        let whole = from == 0 && to == len;

        if let Some(list) = s.list_key(id)
            && !(whole && s.list_single(id))
        {
            tx.select_all_text(list);

            return true;
        }

        if whole {
            tx.select_all_text("blocks");

            return true;
        }
    }

    if s.slash.as_ref().is_some_and(|slash| slash.block == id) {
        match event.key {
            Key::Down => {
                s.slash_step(1);

                if let Some(key) = s.slash_pick_key() {
                    tx.scroll_into_view_in("slash-menu", key);
                }

                return true;
            }
            Key::Up => {
                s.slash_step(-1);

                if let Some(key) = s.slash_pick_key() {
                    tx.scroll_into_view_in("slash-menu", key);
                }

                return true;
            }
            Key::Enter => {
                s.slash_pick();

                return true;
            }
            Key::Escape => {
                s.slash = None;

                return true;
            }
            _ => {}
        }
    }

    if let Key::Text(typed) = &event.key
        && typed == "/"
        && s.slash_opens(id)
    {
        s.open_slash(id);
    }

    if event.key == Key::Backspace {
        let outdent = s
            .blocks
            .iter()
            .find(|block| block.id == id)
            .is_some_and(|block| {
                block.kind.is_list()
                    && block.depth > 0
                    && block.edit.anchor == block.edit.focus
                    && block.edit.focus == 0
            });

        if outdent {
            if s.outdent_list(id) {
                tx.instant();
            }

            return true;
        }

        if s.drop_empty_block() {
            return true;
        }

        if s.backspace_at_start(id) {
            tx.instant();

            return true;
        }

        return false;
    }

    // Enter splits the block. Inside code it stays a plain newline, and with shift held it does
    // too, so a block can hold its own lines.
    if event.key == Key::Enter && !event.mods.shift && !s.in_code_block() {
        if s.enter_list_break(id) {
            tx.instant();

            return true;
        }

        s.split_block(id);
        // The block under the caret swaps to a field at once, without fading in.
        tx.instant();

        return true;
    }

    if event.key == Key::Up && s.caret_first_line(id) {
        let moved = s.move_focus(id, -1);

        if moved {
            s.finish_focus_move(tx);
        }

        return moved;
    }

    if event.key == Key::Down && s.caret_last_line(id) {
        let moved = s.move_focus(id, 1);

        if moved {
            s.finish_focus_move(tx);
        }

        return moved;
    }

    false
}
