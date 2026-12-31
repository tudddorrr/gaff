use std::path::Path;
use std::sync::{Arc, Mutex};

use rune::{Image, TextEdit, Tx};

use super::*;

pub const PHOTO_LINK_KEY: &str = "photo-link-url";
pub const PHOTO_CAPTION_KEY: &str = "photo-caption";
pub const PHOTO_EMPTY_PREFIX: &str = "photo-empty-link-";

// How many bytes a photo may hold, on this device and on the server.
pub(super) const MAX_PHOTO: u64 = 10 * 1024 * 1024;
// A pending fetch's answer, delivered by the task that read the photo.
type Fetched = Arc<Mutex<Option<Result<Vec<u8>, ()>>>>;
pub(super) type Uploaded = Arc<Mutex<Option<Result<String, http::Error>>>>;

/// What the window knows about one photo address.
pub enum PhotoSlot {
    Fetching(Fetched),
    Decoding(Image),
    Ready(Image),
    Failed,
}

/// What a photo block draws right now.
pub enum PhotoView<'a> {
    Loading,
    Ready(&'a Image),
    Failed,
}

/// The address box a photo link or change opens.
pub struct PhotoLink {
    // The block to insert after or turn into the photo; none appends to the document.
    pub target: Option<String>,
    pub url: TextEdit,
}

/// The caption a photo block edits under its picture.
pub struct PhotoCaption {
    pub block: String,
    pub edit: TextEdit,
}

/// An upload still in flight, and where its photo lands when it answers.
pub struct PendingUpload {
    pub id: String,
    pub filename: String,
    pub position: usize,
    pub target: Option<String>,
    pub replace: Option<String>,
    pub(super) result: Uploaded,
}

/// A width drag in progress on one photo block.
#[derive(Clone)]
pub struct PhotoResize {
    pub block: String,
    pub start: f32,
    pub before: Option<f32>,
}

fn lock<T>(cell: &Mutex<Option<Result<T, ()>>>) -> Option<Result<T, ()>> {
    cell.lock().unwrap_or_else(|held| held.into_inner()).take()
}

pub(super) fn mime_for(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();

    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    })
}

pub(super) fn filename_for(path: &Path) -> String {
    path.file_name().map_or_else(
        || words_text(Message::ImageBlock),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub(super) fn words_text(message: Message) -> String {
    text::text(message).into_owned()
}

impl Screen {
    /// Gives the open photo box its keyboard, so a placeholder, prompt or caption edit takes what the person types.
    pub fn focus_photo_fields(&mut self, tx: &mut Tx) {
        let held = tx.focused_path().unwrap_or_default();

        if let Some(id) = self.photo_focus.clone() {
            let key = format!("{PHOTO_EMPTY_PREFIX}{id}");

            if held.contains(&key) {
                self.photo_focus = None;
            } else if self.photo_empty.contains_key(&id) {
                tx.focus(key, false);
            } else {
                self.photo_focus = None;
            }

            return;
        }

        if self.photo_link.is_some() {
            if !held.contains(PHOTO_LINK_KEY) {
                tx.focus(PHOTO_LINK_KEY, false);
            }

            return;
        }

        if self.photo_caption.is_some() && !held.contains(PHOTO_CAPTION_KEY) {
            tx.focus(PHOTO_CAPTION_KEY, false);
        }
    }

    /// The block a pasted photo lands near when no field holds the keyboard.
    pub fn photo_paste_target(&self) -> Option<String> {
        self.focused_block
            .clone()
            .filter(|id| {
                self.blocks
                    .iter()
                    .any(|block| &block.id == id && block.kind.has_field())
            })
            .or_else(|| {
                (self.chosen.len() == 1)
                    .then(|| self.chosen[0].block.clone())
                    .filter(|id| {
                        self.blocks
                            .iter()
                            .any(|block| &block.id == id && block.kind == Block::Image)
                    })
            })
    }

    /// The block a menu's Image or Choose image acts near.
    pub fn photo_target_block(&self) -> Option<String> {
        self.focused_block
            .clone()
            .or_else(|| self.chosen.first().map(|piece| piece.block.clone()))
    }

    /// Files dropped on one block land before or after it at the pointer's height.
    pub fn drop_photo_on_block(
        &mut self,
        block_id: &str,
        files: &[std::path::PathBuf],
        tx: &mut Tx,
    ) {
        let point = tx.drop_point();
        let at = self
            .blocks
            .iter()
            .position(|block| block.id == block_id)
            .map(|index| match point {
                Some(p) if p.h > 0.0 && p.y >= p.h / 2.0 => index + 1,
                _ => index,
            });

        self.drop_photo_files(files, at, tx);
    }

    pub fn set_photo_drop_end(&mut self) {
        self.photo_drop = Some(self.blocks.len());
    }

    fn resolve_photo(&self, url: &str) -> Option<String> {
        let url = url.trim();

        if url.starts_with("/files/") {
            let name = http::photos::local_file(url)?;

            return self
                .base
                .as_ref()
                .map(|base| format!("{base}/files/{name}"));
        }

        if url.starts_with("http://") || url.starts_with("https://") {
            return Some(url.to_string());
        }

        None
    }

    fn start_fetch(&mut self, url: &str, source: String) {
        let cell: Fetched = Arc::new(Mutex::new(None));
        let answer = cell.clone();
        let waker = self.waker.clone();

        crate::sync::runtime().spawn(async move {
            let fetched = http::photos::fetch(&source).await.map_err(|_| ());

            *answer.lock().unwrap_or_else(|held| held.into_inner()) = Some(fetched);
            waker();
        });

        self.photos
            .insert(url.to_string(), PhotoSlot::Fetching(cell));
    }

    /// Fetches, decodes, uploads and cleans up whatever the open document needs now.
    pub fn poll_photos(&mut self) -> bool {
        let mut changed = false;
        let mut motion = false;
        let empty_ids: Vec<String> = self
            .blocks
            .iter()
            .filter(|block| block.kind == Block::Image && block.edit.text.trim().is_empty())
            .map(|block| block.id.clone())
            .collect();
        let before = self.photo_empty.len();

        self.photo_empty.retain(|id, _| empty_ids.contains(id));
        changed |= self.photo_empty.len() != before;

        for id in &empty_ids {
            if !self.photo_empty.contains_key(id) {
                self.photo_empty.insert(id.clone(), TextEdit::default());
                changed = true;
            }
        }

        if self
            .photo_focus
            .as_ref()
            .is_some_and(|id| !self.photo_empty.contains_key(id))
        {
            self.photo_focus = None;
        }

        let current: Vec<(String, String)> = self
            .blocks
            .iter()
            .filter(|block| block.kind == Block::Image && !block.edit.text.trim().is_empty())
            .map(|block| (block.id.clone(), block.edit.text.trim().to_string()))
            .collect();

        for (id, url) in &current {
            if let Some(last) = self.photo_urls.get(id)
                && last != url
            {
                self.photo_prev.insert(id.clone(), last.clone());
            }

            self.photo_urls.insert(id.clone(), url.clone());
        }

        self.photo_urls
            .retain(|id, _| current.iter().any(|(one, _)| one == id));
        let kept_prev: HashMap<String, String> = self
            .photo_prev
            .iter()
            .filter(|(id, old)| {
                current.iter().any(|(one, url)| {
                    one == *id && url != *old && matches!(self.photo_view(url), PhotoView::Loading)
                })
            })
            .map(|(id, old)| (id.clone(), old.clone()))
            .collect();

        self.photo_prev = kept_prev;

        // Uploads that answered land or fail, and leave the pending list.
        let finished: Vec<(PendingUpload, Result<String, http::Error>)> = {
            let mut done = Vec::new();

            self.pending_uploads.retain_mut(|upload| {
                let answer = upload
                    .result
                    .lock()
                    .unwrap_or_else(|held| held.into_inner())
                    .take();

                match answer {
                    Some(result) => {
                        let upload = PendingUpload {
                            id: upload.id.clone(),
                            filename: upload.filename.clone(),
                            position: upload.position,
                            target: upload.target.clone(),
                            replace: upload.replace.clone(),
                            result: upload.result.clone(),
                        };

                        done.push((upload, result));
                        false
                    }
                    None => true,
                }
            });

            done
        };

        for (upload, result) in finished {
            match result {
                Ok(url) => {
                    if let Some(block_id) = upload.replace {
                        if let Some(block) =
                            self.blocks.iter_mut().find(|block| block.id == block_id)
                        {
                            block.edit.amend_text(url.clone());
                        }

                        self.select_replaced_photo(&block_id, &url);
                        motion = true;

                        if self.photo_empty.remove(&block_id).is_some() {
                            if self.photo_focus.as_deref() == Some(block_id.as_str()) {
                                self.photo_focus = None;
                            }

                            let at = self
                                .blocks
                                .iter()
                                .position(|block| block.id == block_id)
                                .map_or(self.blocks.len(), |index| index + 1);

                            self.ensure_photo_field_at(at);
                        }
                    } else if upload.target.is_some() {
                        self.insert_photo_near(upload.target.as_deref(), &url);
                    } else {
                        self.insert_photo_at(upload.position, &url);
                    }

                    changed = true;
                }
                Err(error) => {
                    self.fail_notice(Where::Document, error, None);
                    changed = true;
                }
            }
        }

        let images: Vec<(String, Option<String>)> = self
            .blocks
            .iter()
            .filter(|block| block.kind == Block::Image && !block.edit.text.trim().is_empty())
            .map(|block| {
                let url = block.edit.text.trim().to_string();
                let source = self.resolve_photo(&url);

                (url, source)
            })
            .collect();

        enum Step {
            Start(String),
            Ready(Vec<u8>),
            ReadyImage(Image),
            Failed,
            Keep,
        }

        for (url, source) in images {
            let step = match self.photos.get(&url) {
                None => match source {
                    Some(source) => Step::Start(source),
                    None => Step::Failed,
                },
                Some(PhotoSlot::Fetching(cell)) => match lock(cell) {
                    Some(Ok(bytes)) => Step::Ready(bytes),
                    Some(Err(())) => Step::Failed,
                    None => Step::Keep,
                },
                Some(PhotoSlot::Decoding(image)) if image.error().is_some() => Step::Failed,
                Some(PhotoSlot::Decoding(image)) if image.size().is_some() => {
                    Step::ReadyImage(image.clone())
                }
                Some(PhotoSlot::Decoding(_))
                | Some(PhotoSlot::Ready(_))
                | Some(PhotoSlot::Failed) => Step::Keep,
            };

            match step {
                Step::Start(source) => {
                    self.start_fetch(&url, source);
                    changed = true;
                    motion = true;
                }
                Step::Ready(bytes) => {
                    let image =
                        self.photo_cache
                            .load_scaled(bytes, crate::theme::photo::COLUMN, 2.0);

                    self.photos.insert(url, PhotoSlot::Decoding(image));
                    changed = true;
                }
                Step::ReadyImage(image) => {
                    self.photos.insert(url, PhotoSlot::Ready(image));
                    changed = true;
                    motion = true;
                }
                Step::Failed => {
                    self.photos.insert(url, PhotoSlot::Failed);
                    changed = true;
                    motion = true;
                }
                Step::Keep => {}
            }
        }

        let ready_ids: Vec<String> = self
            .blocks
            .iter()
            .filter(|block| {
                block.kind == Block::Image
                    && !block.edit.text.trim().is_empty()
                    && matches!(self.photo_view(&block.edit.text), PhotoView::Ready(_))
            })
            .map(|block| block.id.clone())
            .collect();

        self.photo_prev.retain(|id, _| !ready_ids.contains(id));
        self.photo_motion = motion;

        changed
    }

    pub(super) fn select_replaced_photo(&mut self, block_id: &str, url: &str) {
        self.selected_photo = Some(block_id.to_string());
        self.chosen = vec![Chosen {
            block: block_id.to_string(),
            from: 0,
            to: url.len(),
        }];
        self.photo_scroll = Some(block_id.to_string());
        self.photo_scroll_armed = false;
    }

    /// The photo's present state, so a block knows which box to draw.
    pub fn photo_view(&self, url: &str) -> PhotoView<'_> {
        match self.photos.get(url.trim()) {
            Some(PhotoSlot::Ready(image)) => PhotoView::Ready(image),
            Some(PhotoSlot::Decoding(image))
                if image.error().is_none() && image.size().is_some() =>
            {
                PhotoView::Ready(image)
            }
            Some(PhotoSlot::Failed) => PhotoView::Failed,
            Some(PhotoSlot::Decoding(image)) if image.error().is_some() => PhotoView::Failed,
            _ => PhotoView::Loading,
        }
    }

    /// Whether a photo block is the one the selection takes in, so it shows its action row.
    pub fn photo_selected(&self, id: &str) -> bool {
        self.selected_photo.as_deref() == Some(id)
    }

    /// Retries a photo whose fetch or decode failed.
    pub fn retry_photo(&mut self, url: &str) {
        self.photos.remove(url.trim());
    }
}
