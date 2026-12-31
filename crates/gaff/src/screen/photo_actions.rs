use std::path::Path;
use std::sync::{Arc, Mutex};

use rune::{TextEdit, Tx};

use super::photos::{
    MAX_PHOTO, PendingUpload, PhotoCaption, PhotoLink, PhotoResize, Uploaded, filename_for,
    mime_for, words_text,
};
use super::*;

impl Screen {
    /// Opens the address box for a new photo near a block, or for one already in the document.
    pub fn open_photo_link(&mut self, target: Option<String>, url: &str) {
        let len = url.len();
        let mut edit = TextEdit::new(url);

        edit.set_caret(len);
        self.photo_link = Some(PhotoLink { target, url: edit });
        self.photo_caption = None;
        self.pending_focus = None;
        self.menu_closed = true;
        self.menu_ready = false;
    }

    pub fn cancel_photo_link(&mut self) {
        if let Some(link) = self.photo_link.take()
            && let Some(id) = link.target
            && self
                .blocks
                .iter()
                .any(|block| block.id == id && block.kind.has_field())
        {
            self.pending_focus = Some(id);
        }
    }

    pub fn apply_photo_link(&mut self) {
        let Some(link) = self.photo_link.take() else {
            return;
        };
        let url = link.url.text.trim().to_string();

        if url.is_empty() {
            return;
        }

        if let Some(id) = link.target.as_deref()
            && let Some(block) = self.blocks.iter_mut().find(|block| block.id == id)
            && block.kind == Block::Image
        {
            block.edit.amend_text(url);

            return;
        }

        self.insert_photo_near(link.target.as_deref(), &url);
    }

    pub fn open_photo_caption(&mut self, block_id: &str) {
        let Some(block) = self.blocks.iter().find(|block| block.id == block_id) else {
            return;
        };
        let held = block.alt.clone().unwrap_or_default();
        let len = held.len();
        let mut edit = TextEdit::new(&held);

        edit.set_caret(len);
        self.clear_selection();
        self.photo_caption = Some(PhotoCaption {
            block: block_id.to_string(),
            edit,
        });
        self.photo_link = None;
        self.pending_focus = None;
        self.menu_closed = true;
        self.menu_ready = false;
    }

    pub fn cancel_photo_caption(&mut self) {
        let Some(caption) = self.photo_caption.take() else {
            return;
        };

        self.select_photo_after_caption(&caption.block);
    }

    pub fn apply_photo_caption(&mut self) {
        let Some(caption) = self.photo_caption.take() else {
            return;
        };
        let value = caption.edit.text.trim().to_string();
        let alt = (!value.is_empty()).then_some(value);

        if let Some(block) = self
            .blocks
            .iter_mut()
            .find(|block| block.id == caption.block)
        {
            block.alt = alt;
        }

        self.select_photo_after_caption(&caption.block);
    }

    fn select_photo_after_caption(&mut self, block_id: &str) {
        if self
            .blocks
            .iter()
            .any(|block| block.id == block_id && block.kind == Block::Image)
        {
            self.selected_photo = Some(block_id.to_string());
        }

        self.photo_focus = None;
        self.pending_focus = None;
    }

    pub(super) fn ensure_photo_field_at(&mut self, at: usize) {
        if self.focused_block.as_ref().is_some_and(|id| {
            self.blocks
                .iter()
                .any(|block| &block.id == id && block.kind.has_field())
        }) {
            return;
        }

        let at = at.min(self.blocks.len());
        let next = self.blocks[at..]
            .iter()
            .find(|block| block.kind.has_field())
            .map(|block| block.id.clone());

        if let Some(id) = next {
            self.focus_block(&id, 0);

            return;
        }

        let previous = self.blocks[..at]
            .iter()
            .rfind(|block| block.kind.has_field())
            .map(|block| (block.id.clone(), block.edit.text.len()));

        if let Some((id, end)) = previous {
            self.focus_block(&id, end);

            return;
        }

        let fresh = self.fresh_block();
        let id = fresh.id.clone();

        self.blocks.insert(at, fresh);
        self.focus_block(&id, 0);
    }

    /// Gives the keyboard to a photo selected with the arrows, with its words in the selection group.
    pub fn select_photo_with_text(&mut self, id: &str, tx: &mut Tx) -> bool {
        let Some(block) = self
            .blocks
            .iter()
            .find(|block| block.id == id && block.kind == Block::Image)
        else {
            return false;
        };
        let read = markdown::block_read(block.kind, &block.edit.text, &crate::theme::kit(true));
        let len = read.shown.len();

        self.clear_selection();
        self.selected_photo = Some(id.to_string());
        self.photo_focus = None;
        self.focused_block = None;
        self.pending_focus = None;
        self.table_edit = None;
        tx.blur();

        if len > 0 {
            tx.select_text(format!("read-{id}"), 0..len);
        }

        tx.instant();

        true
    }

    pub fn finish_focus_move(&mut self, tx: &mut Tx) {
        match self.selected_photo.clone() {
            Some(photo) => {
                self.select_photo_with_text(&photo, tx);
            }
            None => tx.instant(),
        }
    }

    /// Adds a photo block at one place, after a block or at the end when none names a place.
    pub fn insert_photo_near(&mut self, target: Option<&str>, url: &str) -> String {
        let at = target.and_then(|id| self.blocks.iter().position(|block| block.id == id));

        if let Some(index) = at {
            let block = &mut self.blocks[index];

            if block.kind == Block::Text && block.edit.text.trim().is_empty() {
                block.set_kind(Block::Image);
                block.depth = 0;
                block.alt = None;
                block.width = None;
                block.edit.amend_text(url.to_string());

                let id = block.id.clone();

                self.ensure_photo_field_at(index + 1);

                return id;
            }

            return self.insert_photo_at(index + 1, url);
        }

        self.insert_photo_at(self.blocks.len(), url)
    }

    pub(super) fn insert_photo_block_at(&mut self, position: usize, url: &str) -> String {
        let id = self.new_block_id();
        let at = position.min(self.blocks.len());
        let mut edit = TextEdit::new(url);

        edit.set_caret(0);
        self.blocks.insert(
            at,
            LiveBlock {
                id: id.clone(),
                kind: Block::Image,
                raw_kind: None,
                depth: 0,
                code_language: None,
                title: None,
                edit,
                region: None,
                owner: None,
                alt: None,
                width: None,
            },
        );

        id
    }

    pub(super) fn insert_photo_at(&mut self, position: usize, url: &str) -> String {
        let id = self.insert_photo_block_at(position, url);

        self.ensure_photo_field_at(position + 1);

        id
    }

    /// Adds an empty photo block that offers a file or a link, and puts its link field in focus.
    pub fn insert_empty_photo_near(&mut self, target: Option<&str>) -> String {
        let at = target.and_then(|id| self.blocks.iter().position(|block| block.id == id));
        let id = match at {
            Some(index) => {
                let converts = {
                    let block = &self.blocks[index];

                    block.kind == Block::Text && block.edit.text.trim().is_empty()
                };

                match converts {
                    true => {
                        let block = &mut self.blocks[index];

                        block.set_kind(Block::Image);
                        block.depth = 0;
                        block.alt = None;
                        block.width = None;
                        block.edit.amend_text(String::new());

                        block.id.clone()
                    }
                    false => self.insert_photo_block_at(index + 1, ""),
                }
            }
            None => self.insert_photo_block_at(self.blocks.len(), ""),
        };

        self.photo_empty.insert(id.clone(), TextEdit::default());
        self.photo_focus = Some(id.clone());
        self.photo_link = None;
        self.photo_caption = None;
        self.pending_focus = None;
        self.menu_closed = true;
        self.menu_ready = false;

        id
    }

    /// Turns an empty photo block's link field into the photo's address.
    pub fn apply_empty_photo(&mut self, block_id: &str) {
        let Some(edit) = self.photo_empty.get(block_id) else {
            return;
        };
        let url = edit.text.trim().to_string();

        if url.is_empty() {
            return;
        }

        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == block_id) {
            block.edit.amend_text(url);
        }

        self.photo_empty.remove(block_id);

        if self.selected_photo.as_deref() == Some(block_id) {
            self.selected_photo = None;
        }

        if self.photo_focus.as_deref() == Some(block_id) {
            self.photo_focus = None;
        }

        let at = self
            .blocks
            .iter()
            .position(|block| block.id == block_id)
            .map_or(self.blocks.len(), |index| index + 1);

        self.ensure_photo_field_at(at);
    }

    pub fn delete_photo(&mut self, block_id: &str, tx: &mut Tx) {
        let Some(index) = self.blocks.iter().position(|block| block.id == block_id) else {
            return;
        };

        self.blocks.remove(index);
        self.clear_selection();
        self.photo_caption = None;
        self.photo_link = None;
        self.photo_empty.remove(block_id);

        if self.photo_focus.as_deref() == Some(block_id) {
            self.photo_focus = None;
        }

        tx.clear_text_selection();

        if self.blocks.is_empty() {
            let fresh = self.fresh_block();

            self.blocks.push(fresh);
        }

        self.ensure_photo_field_at(index);
        tx.instant();
    }

    /// Opens the system file picker to replace an existing photo's file.
    pub fn replace_photo_file(&mut self, block_id: String, tx: &mut Tx) {
        let options = rune::FileDialogOptions {
            title: words_text(Message::ChoosePhoto),
            filters: vec![(
                words_text(Message::ImageBlock),
                vec![
                    "png".to_string(),
                    "jpg".to_string(),
                    "jpeg".to_string(),
                    "gif".to_string(),
                    "webp".to_string(),
                ],
            )],
            ..Default::default()
        };

        tx.open_file(options, move |s: &mut Screen, result, _tx| match result {
            Ok(Some(path)) => s.upload_photo_path(&path, None, Some(&block_id)),
            Ok(None) => {}
            Err(_) => s.fail_photo(Message::PhotoUploadFailed),
        });
    }

    pub(crate) fn fail_photo(&mut self, message: Message) {
        self.notice = Some(Notice::failure(Where::Document, words_text(message), None));
    }

    fn validate_photo_bytes(&mut self, bytes: usize) -> bool {
        if bytes as u64 > MAX_PHOTO {
            self.fail_photo(Message::PhotoTooLarge);

            return false;
        }

        if bytes == 0 {
            self.fail_photo(Message::NotImage);

            return false;
        }

        true
    }

    fn load_photo_path(&mut self, path: &Path) -> Option<(Vec<u8>, &'static str, String)> {
        let Some(mime) = mime_for(path) else {
            self.fail_photo(Message::NotImage);

            return None;
        };

        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_PHOTO => {
                self.fail_photo(Message::PhotoTooLarge);

                return None;
            }
            Ok(_) => {}
            Err(_) => {
                self.fail_photo(Message::PhotoUploadFailed);

                return None;
            }
        }

        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.fail_photo(Message::PhotoUploadFailed);

                return None;
            }
        };

        if !self.validate_photo_bytes(bytes.len()) {
            return None;
        }

        Some((bytes, mime, filename_for(path)))
    }

    fn upload_photo_path(&mut self, path: &Path, target: Option<&str>, replace: Option<&str>) {
        let Some((bytes, mime, filename)) = self.load_photo_path(path) else {
            return;
        };

        self.start_upload(bytes, mime, filename, target, replace, None);
    }

    pub(crate) fn paste_photo(&mut self, bytes: Vec<u8>, target: Option<&str>, tx: &mut Tx) {
        if !self.validate_photo_bytes(bytes.len()) {
            return;
        }

        self.start_upload(
            bytes,
            "image/png",
            "image.png".to_string(),
            target,
            None,
            None,
        );
        tx.instant();
    }

    fn start_upload(
        &mut self,
        bytes: Vec<u8>,
        mime: &'static str,
        filename: String,
        target: Option<&str>,
        replace: Option<&str>,
        position: Option<usize>,
    ) {
        let Some(base) = self.base.clone() else {
            self.fail_photo(Message::PhotoUploadFailed);

            return;
        };
        let position = position.unwrap_or_else(|| match target {
            Some(id) => match self.blocks.iter().position(|block| block.id == id) {
                Some(index) => {
                    let block = &self.blocks[index];
                    let converts = block.kind == Block::Text && block.edit.text.trim().is_empty();

                    match converts {
                        true => index,
                        false => index + 1,
                    }
                }
                None => self.blocks.len(),
            },
            None => self.blocks.len(),
        });
        let cell: Uploaded = Arc::new(Mutex::new(None));
        let answer = cell.clone();
        let waker = self.waker.clone();

        crate::sync::runtime().spawn(async move {
            let uploaded = http::photos::upload(&base, mime, bytes).await;

            *answer.lock().unwrap_or_else(|held| held.into_inner()) = Some(uploaded);
            waker();
        });

        let id = self.new_block_id();

        self.pending_uploads.push(PendingUpload {
            id,
            filename,
            position,
            target: target.map(str::to_string),
            replace: replace.map(str::to_string),
            result: cell,
        });
    }

    /// Files dropped on one block land before or after it at the pointer's height.
    pub fn drop_photo_files(
        &mut self,
        files: &[std::path::PathBuf],
        at: Option<usize>,
        tx: &mut Tx,
    ) {
        self.photo_drop = None;

        if files.is_empty() {
            return;
        }

        let start = at.unwrap_or(self.blocks.len());
        let mut offset = 0;

        for path in files {
            let Some((bytes, mime, filename)) = self.load_photo_path(path) else {
                continue;
            };

            self.start_upload(bytes, mime, filename, None, None, Some(start + offset));
            offset += 1;
        }

        tx.instant();
    }

    pub fn photo_drop_hover(&mut self, block_id: &str, over: bool) {
        if over {
            if let Some(index) = self.blocks.iter().position(|block| block.id == block_id) {
                self.photo_drop = Some(index);
            }
        } else {
            self.photo_drop = None;
        }
    }

    pub fn photo_drop_move(&mut self, block_id: &str, y: f32, height: f32) {
        if let Some(index) = self.blocks.iter().position(|block| block.id == block_id) {
            let after = height > 0.0 && y >= height / 2.0;

            self.photo_drop = Some(index + usize::from(after));
        }
    }

    pub fn photo_drop_clear(&mut self) {
        self.photo_drop = None;
    }

    pub fn photo_resize_start(&mut self, block_id: &str, width: f32) {
        let before = self
            .blocks
            .iter()
            .find(|block| block.id == block_id)
            .and_then(|block| block.width);

        self.photo_resize = Some(PhotoResize {
            block: block_id.to_string(),
            start: width,
            before,
        });
    }

    pub fn photo_resize_cancel(&mut self, block_id: &str) {
        let Some(resize) = self
            .photo_resize
            .clone()
            .filter(|one| one.block == block_id)
        else {
            return;
        };

        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == block_id) {
            block.width = resize.before;
        }
    }

    pub fn photo_resize_to(&mut self, block_id: &str, dx: f32) {
        let Some(resize) = self
            .photo_resize
            .clone()
            .filter(|one| one.block == block_id)
        else {
            return;
        };
        let next = (resize.start + dx / crate::theme::photo::COLUMN)
            .clamp(crate::theme::photo::MIN_WIDTH, 1.0);
        let next = (next * 1000.0).round() / 1000.0;

        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == block_id) {
            block.width = Some(next);
        }
    }

    pub fn photo_resize_end(&mut self) {
        self.photo_resize = None;
    }

    /// The pending upload replacing a block, if one is in flight.
    pub fn pending_replace(&self, block_id: &str) -> Option<&PendingUpload> {
        self.pending_uploads
            .iter()
            .find(|upload| upload.replace.as_deref() == Some(block_id))
    }

    /// The pending uploads whose place is at one index of the block list.
    pub fn pending_at(&self, index: usize) -> Vec<&PendingUpload> {
        self.pending_uploads
            .iter()
            .filter(|upload| {
                upload.replace.is_none() && upload.position.min(self.blocks.len()) == index
            })
            .collect()
    }

    /// Whether the document's own chords have no prompt or field in front of them.
    pub fn document_keys_free(&self) -> bool {
        self.open.is_some()
            && !self.searching
            && self.linking.is_none()
            && self.photo_link.is_none()
    }

    /// Whether a drag is still growing the selection, so a photo's action row waits for the release.
    pub fn selection_is_dragging(&self) -> bool {
        self.menu_dragging
    }

    /// Moves from a selected photo into the next field below, adding a text block under it when none stands.
    pub fn focus_under_photo(&mut self) -> bool {
        let Some((_, index)) = self.selected_photo_at() else {
            return false;
        };

        if let Some(next) = self.blocks[index + 1..]
            .iter()
            .position(|block| block.kind.has_field() || block.kind == Block::Image)
            .map(|offset| index + 1 + offset)
        {
            if self.blocks[next].kind == Block::Image {
                self.selected_photo = Some(self.blocks[next].id.clone());
                self.focused_block = None;
                self.pending_focus = None;
                self.table_edit = None;

                return true;
            }

            let next_id = self.blocks[next].id.clone();

            self.focus_block(&next_id, 0);

            return true;
        }

        let fresh = self.fresh_block();
        let new_id = fresh.id.clone();

        self.blocks.insert(index + 1, fresh);
        self.focus_block(&new_id, 0);

        true
    }

    /// Moves from a selected photo into the previous field above, adding a text block over it when none stands.
    pub fn focus_above_photo(&mut self) -> bool {
        let Some((_, index)) = self.selected_photo_at() else {
            return false;
        };

        if let Some(previous) = self.blocks[..index]
            .iter()
            .rposition(|block| block.kind.has_field() || block.kind == Block::Image)
        {
            if self.blocks[previous].kind == Block::Image {
                self.selected_photo = Some(self.blocks[previous].id.clone());
                self.focused_block = None;
                self.pending_focus = None;
                self.table_edit = None;

                return true;
            }

            let previous_id = self.blocks[previous].id.clone();
            let end = self.blocks[previous].edit.text.len();

            self.focus_block(&previous_id, end);

            return true;
        }

        let fresh = self.fresh_block();
        let new_id = fresh.id.clone();

        self.blocks.insert(index, fresh);
        self.focus_block(&new_id, 0);

        true
    }

    fn selected_photo_at(&mut self) -> Option<(String, usize)> {
        let id = self.selected_photo.clone()?;
        let index = self.blocks.iter().position(|block| block.id == id)?;

        self.clear_selection();

        Some((id, index))
    }
}
