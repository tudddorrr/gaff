use rune::{El, Key, KeyEvent, TextStyle, Transition, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, TextInput};

use crate::icons as marks;
use crate::screen::{
    LiveBlock, PHOTO_CAPTION_KEY, PHOTO_EMPTY_PREFIX, PHOTO_LINK_KEY, PendingUpload, PhotoView,
    Screen,
};
use crate::text::{self as words, Message};
use crate::theme::{self, font, space, stroke};

fn caption_style(k: &Kit) -> TextStyle {
    TextStyle {
        size: font::XS,
        line_height: 0.0,
        ..k.ty.ui
    }
}

fn action_button(
    k: &Kit,
    key: String,
    glyph: &'static rune::Icon,
    message: Message,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    let label = words::text(message).into_owned();

    Button::new(label)
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .leading_with(move |color| icon(glyph, font::MD).color(color))
        .on_press(press)
        .build(k)
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .radius(k.radius.sm)
        .key(key)
        .shrink_by(0.0)
}

fn placeholder_box(k: &Kit, key: &str, icon_size: f32, body: El) -> El {
    col()
        .key(key.to_string())
        .w_full()
        .h(theme::block::EMBED_HEIGHT)
        .fill(k.c.layer_02)
        .radius(k.radius.md)
        .center()
        .gap(space::SM)
        .px(space::SM)
        .child(
            icon(&marks::IMAGE, icon_size)
                .color(k.c.icon_muted)
                .a11y_hidden(),
        )
        .child(body)
        .transition(Transition::opacity())
        .instant_changes()
}

fn select_press(id: String, locked: bool) -> impl Fn(&mut Screen, &mut Tx) + 'static {
    move |s: &mut Screen, tx: &mut Tx| super::editor_read::select_embed(s, tx, &id, locked)
}

/// One photo block: the picture at its width, its caption, its selected controls and its states.
pub(crate) fn block(
    s: &Screen,
    k: &Kit,
    block: &LiveBlock,
    id: &str,
    locked: bool,
    body: El,
) -> El {
    let url = block.edit.text.trim().to_string();
    let selected = s.photo_selected(id);
    let caption_open = s
        .photo_caption
        .as_ref()
        .is_some_and(|caption| caption.block == id);
    let replacing = s.pending_replace(id);
    let view = s.photo_view(&url);
    let previous = if matches!(&view, PhotoView::Ready(_)) {
        None
    } else {
        s.photo_prev
            .get(id)
            .filter(|old| matches!(s.photo_view(old), PhotoView::Ready(_)))
            .map(|old| (old.clone(), s.photo_view(old)))
    };
    let (shown_url, shown_view) = match &previous {
        Some((old, old_view)) => (old.as_str(), old_view),
        None => (url.as_str(), &view),
    };
    let ratio = match &shown_view {
        PhotoView::Ready(image) => image
            .size()
            .map_or(1.0, |[width, height]| width as f32 / height.max(1) as f32),
        _ => 1.0,
    };
    let width = block.width.map_or_else(
        || (crate::theme::photo::MAX_HEIGHT * ratio / crate::theme::photo::COLUMN).min(1.0),
        |width| width.clamp(crate::theme::photo::MIN_WIDTH, 1.0),
    );
    let ready = matches!(&shown_view, PhotoView::Ready(_));
    let link_editing = s
        .photo_link
        .as_ref()
        .is_some_and(|link| link.target.as_deref() == Some(id));

    let media = match &shown_view {
        _ if replacing.is_some() && shown_url.is_empty() => {
            let upload = replacing.expect("checked above");
            let note = row()
                .gap(space::XS)
                .items_center()
                .justify_center()
                .child(
                    text(upload.filename.clone())
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .max_lines(1),
                )
                .child(
                    text(words::text(Message::UploadingPhoto).into_owned())
                        .font(k.ty.small)
                        .color(k.c.text_faint)
                        .max_lines(1),
                );

            placeholder_box(k, &format!("photo-box-{id}-uploading"), font::XXL, note)
                .on_press(select_press(id.to_string(), locked))
                .child(body.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
        }
        _ if shown_url.is_empty() => empty_photo_box(s, k, id),
        PhotoView::Ready(image) => {
            let mut boxed = col()
                .key(format!("photo-media-{id}-{shown_url}"))
                .w_frac(width)
                .aspect_ratio(ratio)
                .transition(Transition::opacity())
                .instant_changes();

            boxed = boxed
                .child(
                    el().key(format!("photo-image-{id}"))
                        .w_full()
                        .h_full()
                        .radius(k.radius.sm)
                        .pixels(image.pixels())
                        .on_press({
                            let id = id.to_string();

                            move |s: &mut Screen, tx: &mut Tx| {
                                super::editor_read::select_embed(s, tx, &id, locked)
                            }
                        }),
                )
                .child(body.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));

            if selected && !caption_open && ready {
                let start_width = width;
                let drag_id = id.to_string();

                boxed = boxed.child(
                    el().key(format!("photo-resize-{id}"))
                        .w(space::LG)
                        .h(space::XXXL)
                        .pin_frac(None, Some(0.5), Some(0.0), None)
                        .mt(-space::LG)
                        .center()
                        .fill(k.c.bg_base)
                        .border(stroke::HAIRLINE, k.c.border_base)
                        .radius(k.radius.sm)
                        .cursor(rune::Cursor::ResizeEw)
                        .keeps_text_selection()
                        .preserve_focus_on_press(true)
                        .child(
                            icon(&marks::GRIP_VERTICAL, font::MD)
                                .color(k.c.icon_muted)
                                .a11y_hidden(),
                        )
                        .on_drag(move |s: &mut Screen, d: &mut rune::Drag, _: &mut Tx| {
                            if d.phase == rune::Phase::Down {
                                s.photo_resize_start(&drag_id, start_width);
                            }

                            if d.phase == rune::Phase::Up && d.cancelled() {
                                s.photo_resize_cancel(&drag_id);
                            } else if d.phase != rune::Phase::Down && s.photo_resize.is_some() {
                                s.photo_resize_to(&drag_id, d.dx);
                            }

                            if d.phase == rune::Phase::Up {
                                s.photo_resize_end();
                            }
                        }),
                );
            }

            boxed
        }
        PhotoView::Loading => {
            let note = text(words::text(Message::LoadingPhoto).into_owned())
                .font(k.ty.small)
                .color(k.c.text_muted)
                .max_lines(1);

            placeholder_box(
                k,
                &format!("photo-box-{id}-{shown_url}-loading"),
                font::XXL,
                note,
            )
            .on_press(select_press(id.to_string(), locked))
            .child(body.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
        }
        PhotoView::Failed => {
            let retry_url = url.clone();
            let note = text(words::text(Message::PhotoFailed).into_owned())
                .font(k.ty.small)
                .color(k.c.text_muted)
                .max_lines(1);
            let retry = Button::new(words::text(Message::Retry).into_owned())
                .variant(ButtonVariant::GhostMuted)
                .control_size(ControlSize::Regular)
                .on_press(move |s: &mut Screen, tx: &mut Tx| {
                    s.retry_photo(&retry_url);
                    tx.instant();
                })
                .build(k)
                .h(theme::ROW_HEIGHT)
                .px(space::SM)
                .radius(k.radius.sm)
                .key(format!("photo-retry-{id}"));

            placeholder_box(
                k,
                &format!("photo-box-{id}-{shown_url}-failed"),
                font::XXL,
                col().gap(space::SM).items_center().child(note).child(retry),
            )
            .on_press(select_press(id.to_string(), locked))
            .child(body.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
        }
    };

    let mut stack = col()
        .w_full()
        .gap(space::SM)
        .transition(Transition::none())
        .child(media);

    if let Some(caption) = block.alt.as_deref().filter(|alt| !alt.is_empty())
        && !caption_open
    {
        let press_id = id.to_string();

        stack = stack.child(
            text(caption.to_string())
                .font(caption_style(k))
                .color(k.c.text_faint)
                .max_lines(2)
                .key(format!("photo-caption-{id}"))
                .on_press(move |s: &mut Screen, tx: &mut Tx| {
                    super::editor_read::select_embed(s, tx, &press_id, locked)
                }),
        );
    }

    if caption_open {
        stack = stack.child(caption_field(s, k));
    }

    if link_editing {
        stack = stack.child(link_field(s, k));
    } else if selected && !caption_open && replacing.is_none() && !s.selection_is_dragging() {
        let change_id = id.to_string();
        let change_url = url.clone();
        let caption_id = id.to_string();
        let replace_id = id.to_string();
        let delete_id = id.to_string();

        let change = action_button(
            k,
            format!("photo-link-{id}"),
            &marks::LINK,
            Message::ChangeLink,
            move |s, tx| {
                s.open_photo_link(Some(change_id.clone()), &change_url);
                tx.instant();
            },
        );
        let caption = action_button(
            k,
            format!("photo-edit-caption-{id}"),
            &marks::PENCIL,
            Message::EditCaption,
            move |s, tx| {
                s.open_photo_caption(&caption_id);
                tx.instant();
            },
        );
        let replace = action_button(
            k,
            format!("photo-replace-{id}"),
            &marks::REPLACE,
            Message::ReplaceFile,
            move |s, tx| s.replace_photo_file(replace_id.clone(), tx),
        );
        let delete = action_button(
            k,
            format!("photo-delete-{id}"),
            &marks::TRASH,
            Message::Delete,
            move |s, tx| s.delete_photo(&delete_id, tx),
        );

        stack = stack.child(
            row()
                .key(format!("photo-actions-{id}"))
                .w_fit()
                .min_h(theme::ROW_HEIGHT)
                .gap(space::SM)
                .items_center()
                .keeps_text_selection()
                .preserve_focus_on_press(true)
                .transition(Transition::none())
                .children([change, caption, replace, delete]),
        );
    }

    stack
}

fn empty_photo_box(s: &Screen, k: &Kit, id: &str) -> El {
    let key = format!("{PHOTO_EMPTY_PREFIX}{id}");
    let field = match s.photo_empty.get(id) {
        Some(edit) => {
            let block_id = id.to_string();

            TextInput::new(edit)
                .label(words::text(Message::PhotoLinkPrompt).into_owned())
                .placeholder(words::text(Message::PhotoLinkPrompt).into_owned())
                .width(None)
                .height(theme::ROW_HEIGHT)
                .on_edit(move |s: &mut Screen| {
                    s.photo_empty
                        .get_mut(&block_id)
                        .expect("the empty photo field stands while its block holds no address")
                })
                .on_submit({
                    let block_id = id.to_string();

                    move |s: &mut Screen, tx: &mut Tx| {
                        s.apply_empty_photo(&block_id);
                        tx.instant();
                    }
                })
                .on_key_preview({
                    let block_id = id.to_string();

                    move |s: &mut Screen, event: &KeyEvent, tx: &mut Tx| match event.key {
                        Key::Enter => {
                            s.apply_empty_photo(&block_id);
                            tx.instant();

                            true
                        }
                        _ => false,
                    }
                })
                .build(k)
                .key(key)
                .no_focus_ring()
        }
        None => el(),
    };
    let drop_id = id.to_string();
    let drop = col()
        .key(format!("photo-empty-drop-{id}"))
        .transition(Transition::none())
        .w_full()
        .min_h(space::XXXXL * 2.0)
        .center()
        .gap(space::SM)
        .px(space::MD)
        .py(space::MD)
        .fill(k.c.page)
        .border(stroke::HAIRLINE, k.c.border_base)
        .border_dash(space::XS, space::XS)
        .radius(k.radius.sm)
        .cursor(rune::Cursor::Pointer)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut Screen, tx: &mut Tx| {
            s.replace_photo_file(drop_id.clone(), tx);
            tx.instant();
        })
        .child(
            icon(&marks::IMAGE, font::XXL)
                .color(k.c.icon_muted)
                .a11y_hidden(),
        )
        .child(
            text(words::text(Message::DropPhotoHere).into_owned())
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    let label_style = caption_style(k);

    col()
        .key(format!("photo-empty-{id}"))
        .transition(Transition::none())
        .w_full()
        .min_h(theme::block::EMBED_HEIGHT)
        .fill(k.c.layer_02)
        .radius(k.radius.md)
        .justify_center()
        .gap(space::SM)
        .padding(space::MD)
        .child(drop)
        .child(
            row()
                .w_full()
                .gap(space::SM)
                .items_center()
                .child(
                    text(words::text(Message::UseLinkPrefix).into_owned())
                        .font(label_style)
                        .color(k.c.text_muted),
                )
                .child(col().grow(1.0).min_w(0.0).child(field)),
        )
}

fn link_field(s: &Screen, k: &Kit) -> El {
    let input = TextInput::new(
        &s.photo_link
            .as_ref()
            .expect("the link field stands while a photo link edits")
            .url,
    )
    .label(words::text(Message::Link).into_owned())
    .placeholder(words::text(Message::PhotoLinkPrompt).into_owned())
    .width(None)
    .height(theme::ROW_HEIGHT)
    .on_edit(|s: &mut Screen| match s.photo_link.as_mut() {
        Some(link) => &mut link.url,
        None => &mut s.photo_scratch,
    })
    .on_key_preview(
        |s: &mut Screen, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Escape => {
                s.cancel_photo_link();
                tx.instant();

                true
            }
            Key::Enter => {
                s.apply_photo_link();
                tx.instant();

                true
            }
            _ => false,
        },
    )
    .build(k)
    .key(PHOTO_LINK_KEY.to_string())
    .no_focus_ring();
    let cancel = Button::new(words::text(Message::Cancel).into_owned())
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Regular)
        .on_press(|s: &mut Screen, tx: &mut Tx| {
            s.cancel_photo_link();
            tx.instant();
        })
        .build(k)
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .radius(k.radius.sm)
        .key("photo-link-cancel");
    let apply = Button::new(words::text(Message::Apply).into_owned())
        .control_size(ControlSize::Regular)
        .on_press(|s: &mut Screen, tx: &mut Tx| {
            s.apply_photo_link();
            tx.instant();
        })
        .build(k)
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .radius(k.radius.sm)
        .key("photo-link-apply");

    row()
        .key("photo-link-edit")
        .w_full()
        .gap(space::SM)
        .items_center()
        .keeps_text_selection()
        .preserve_focus_on_press(true)
        .child(col().grow(1.0).min_w(0.0).child(input))
        .child(cancel)
        .child(apply)
}

fn caption_field(s: &Screen, k: &Kit) -> El {
    TextInput::new(
        &s.photo_caption
            .as_ref()
            .expect("the caption field stands while a photo caption edits")
            .edit,
    )
    .label(words::text(Message::Caption).into_owned())
    .placeholder(words::text(Message::CaptionPrompt).into_owned())
    .width(None)
    .height(theme::ROW_HEIGHT)
    .on_edit(|s: &mut Screen| match s.photo_caption.as_mut() {
        Some(caption) => &mut caption.edit,
        None => &mut s.photo_scratch,
    })
    .on_submit(|s: &mut Screen, tx: &mut Tx| {
        s.apply_photo_caption();
        tx.blur();
        tx.instant();
    })
    .on_blur(|s: &mut Screen, _: &mut Tx| s.apply_photo_caption())
    .on_key_preview(
        |s: &mut Screen, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Escape => {
                s.cancel_photo_caption();
                tx.blur();
                tx.instant();

                true
            }
            Key::Enter => {
                s.apply_photo_caption();
                tx.blur();
                tx.instant();

                true
            }
            _ => false,
        },
    )
    .build(k)
    .key(PHOTO_CAPTION_KEY.to_string())
    .no_focus_ring()
    .w_full()
}

/// The line and hint that say where dropped files will land in the document.
pub(crate) fn drop_line(k: &Kit) -> El {
    col()
        .key("photo-drop-line")
        .w_full()
        .gap(space::SM)
        .child(
            row()
                .gap(space::SM)
                .items_center()
                .child(
                    icon(&marks::IMAGE, font::SM)
                        .color(k.c.text_accent)
                        .a11y_hidden(),
                )
                .child(
                    text(words::text(Message::DropPhoto).into_owned())
                        .font(caption_style(k))
                        .color(k.c.text_accent),
                ),
        )
        .child(el().w_full().h(stroke::MARKER).fill(k.c.text_accent))
}

/// One dropped or picked photo's uploading block, shown until the upload answers.
pub(crate) fn uploading(k: &Kit, upload: &PendingUpload) -> El {
    let body = col()
        .gap(space::XXS)
        .items_center()
        .child(
            text(upload.filename.clone())
                .font(k.ty.small)
                .color(k.c.text_muted)
                .max_lines(1),
        )
        .child(
            text(words::text(Message::UploadingPhoto).into_owned())
                .font(caption_style(k))
                .color(k.c.text_faint),
        );

    placeholder_box(k, &format!("photo-upload-{}", upload.id), font::XXL, body)
}

/// Interleaves the drop marker and the uploading blocks at the places the block list names.
pub(crate) fn slots(s: &Screen, k: &Kit, views: Vec<El>, starts: Vec<usize>) -> Vec<El> {
    let mut shown: Vec<El> = Vec::with_capacity(views.len());
    let mut at_block = 0;

    for (view, start) in views.into_iter().zip(starts) {
        for place in at_block..=start {
            if s.photo_drop == Some(place) {
                shown.push(drop_line(k));
            }

            for upload in s.pending_at(place) {
                shown.push(uploading(k, upload));
            }
        }

        shown.push(view);
        at_block = start + 1;
    }

    for place in at_block..=s.blocks.len() {
        if s.photo_drop == Some(place) {
            shown.push(drop_line(k));
        }

        for upload in s.pending_at(place) {
            shown.push(uploading(k, upload));
        }
    }

    shown
}

/// Glides the document so a replaced photo's top sits at the top of the pane, only when it is not fully in view.
pub(crate) fn scroll_replaced(s: &mut Screen, tx: &mut Tx) {
    let Some(id) = s.photo_scroll.clone() else {
        return;
    };
    let ready = s.blocks.iter().any(|block| {
        block.id == id
            && block.kind == crate::ui::markdown::Block::Image
            && matches!(s.photo_view(&block.edit.text), PhotoView::Ready(_))
    });

    if !ready || s.photo_scroll_armed {
        return;
    }

    s.photo_scroll_armed = true;
    tx.read_scroll_offset("doc-scroll", move |s: &mut Screen, pos, tx| {
        let Some(pos) = pos else {
            s.photo_scroll = None;
            s.photo_scroll_armed = false;

            return;
        };

        s.photo_scroll_offset = pos.offset[1];
        tx.read_layout("doc-scroll", move |s: &mut Screen, viewport, tx| {
            let Some(viewport) = viewport else {
                s.photo_scroll = None;
                s.photo_scroll_armed = false;

                return;
            };

            tx.read_layout(
                format!("photo-image-{id}"),
                move |s: &mut Screen, rect, tx| {
                    s.photo_scroll_armed = false;
                    let Some(rect) = rect else {
                        return;
                    };
                    let fully_visible =
                        rect[1] >= viewport[1] && rect[1] + rect[3] <= viewport[1] + viewport[3];

                    if !fully_visible {
                        let y = (s.photo_scroll_offset + rect[1] - viewport[1]).max(0.0);

                        tx.scroll_to("doc-scroll", 0.0, y);
                    }

                    s.photo_scroll = None;
                },
            );
        });
    });
}

/// Fetches photos, keeps their motion and follows a replaced one to the top of the pane.
pub(crate) fn poll(s: &mut Screen, tx: &mut Tx) -> bool {
    let changed = s.poll_photos();

    if s.photo_motion {
        tx.animated();
        s.photo_motion = false;
    }

    scroll_replaced(s, tx);

    changed
}

/// Takes Up or Down on a selected photo and puts the keyboard in the block beside it.
pub(crate) fn photo_down(s: &mut Screen, event: &KeyEvent, tx: &mut Tx) -> bool {
    let move_focus = match event.key {
        Key::Up => Screen::focus_above_photo,
        Key::Down => Screen::focus_under_photo,
        _ => return false,
    };

    if event.is_command_chord()
        || s.open.is_none()
        || s.settings
        || s.searching
        || tx.focused().is_some()
        || s.selected_photo.is_none()
    {
        return false;
    }

    if move_focus(s) {
        s.finish_focus_move(tx);

        true
    } else {
        false
    }
}
