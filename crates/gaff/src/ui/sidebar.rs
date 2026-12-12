use rune::{
    Drag, El, Phase, PointerPress, PopupItem, PopupMenu, ScrollSpec, Tx, col, el, row, text,
};
use rune_kit::shell::SidebarRow;
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, IconButton, IconButtonVariant, Kit};

use crate::keys::Action;
use crate::screen::{Confirm, Screen};
use crate::text::{self as words, BRAND, Message};
use crate::theme::{self, font, icon as marks, space, stroke};
use crate::tree::{Child, Drop, Row};

// The room past the last row is two rows deep, so a carry to the foot of the list is easy to land.
const TAIL_ROWS: f32 = 2.;

pub fn sidebar(s: &Screen, k: &Kit) -> El {
    let width = s.sidebar;
    let line = s
        .drag
        .as_ref()
        .and_then(|drag| drag.drop.as_ref())
        .and_then(|drop| s.line_of(drop));
    // The rows sit in a list of the app's own: the kit's sidebar fades the end of its content,
    // and a fade over the last of five rows reads as a stray one.
    let mut listed: Vec<El> = Vec::new();

    // A drop at the head of the tree draws above the first row.
    if let Some(line) = &line
        && line.under.is_none()
    {
        listed.push(drop_line(k, line.depth));
    }

    for (child, depth) in s.rows() {
        let id = child.row();
        let renaming = s.renaming.as_ref() == Some(&id);
        let aimed = s
            .drag
            .as_ref()
            .and_then(|drag| drag.drop.clone())
            .is_some_and(|drop| match &drop {
                Drop::Inside(folder) => matches!(&id, Row::Folder(one) if one == folder),
                _ => false,
            });
        let open = match &child {
            Child::Folder(folder) => s.is_expanded(&folder.id),
            Child::Document(_) => false,
        };
        let mark = match (&child, open) {
            (Child::Folder(_), true) => &rune_kit::glyphs::FOLDER_OPEN,
            (Child::Folder(_), false) => &rune_kit::glyphs::FOLDER,
            (Child::Document(_), _) => &rune_kit::glyphs::FILE_TEXT,
        };
        let name = child.name().to_string();
        let selected = s.selected.as_ref() == Some(&id) || aimed;
        // The mark is handed over as the row's leading element, so its shape follows the folder's
        // open state on every commit, and its ink follows the row's: a row in force reads whole.
        let ink = match selected {
            true => k.c.text_base,
            false => k.c.icon_muted,
        };
        let lead = col()
            .key("mark")
            .w(space::LG)
            .h(space::LG)
            .center()
            .child(rune::icon(mark, font::SM).color(ink));

        let mut built = SidebarRow::new(name)
            .avatar(lead)
            .depth(depth as u8)
            .height(theme::ROW_HEIGHT)
            .selected(selected)
            .on_select({
                let id = id.clone();

                move |s: &mut Screen, _: &mut Tx| press(s, &id)
            });
        built = renaming_field(built, s, renaming);

        let mut element = built.build(k).key(format!("row/{}", id.key()));
        element = row_menu(element, &id);
        element = carry(element, &id);

        // The list springs a moved row into its new place, because the row keeps its key.
        element = element.motion(k.motion.control);

        // A carried row hears the pointer over every other row, so the target is the row under it.
        // The handler stays on the row whether or not a carry runs, because the row it will cross
        // was drawn before the carry began.
        element = element.on_pointer_move_local({
            let id = id.clone();

            move |s: &mut Screen, p: rune::PointerEvent, _: &mut Tx| s.aim(&id, f64::from(p.y))
        });

        listed.push(element);

        // The line sits under the row it follows, before any of that row's children.
        if let Some(line) = &line
            && line.under.as_ref() == Some(&id)
        {
            listed.push(drop_line(k, line.depth));
        }
    }

    let rows = col()
        .key("tree")
        .w_full()
        .role("list")
        .label(words::text(Message::Documents).into_owned())
        .pb(space::SM)
        .gap(theme::ROW_GAP)
        .children(listed)
        .child(tail());

    let head = header(k);

    col()
        .key("sidebar")
        .w(width)
        .h_full()
        .min_w(0.0)
        .fill(k.c.page)
        // The panel keeps the same 8 round it that the settings rail does, so a row of one and a
        // row of the other stand on one edge.
        .padding(space::SM)
        .border_sides([0.0, stroke::HAIRLINE, 0.0, 0.0], k.c.border_base)
        .child(head)
        .child(
            col()
                .key("tree-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
        // The foot of the tree: how the room stands, and the page that sets the agent up.
        .child(
            col()
                .key("sidebar-foot")
                .w_full()
                .pt(space::XS)
                .gap(space::XS)
                .child(live(s, k))
                .child(
                    SidebarRow::new(words::text(Message::Settings).into_owned())
                        .icon(&marks::SETTINGS)
                        .height(theme::ROW_HEIGHT)
                        .on_select(|s: &mut Screen, tx: &mut Tx| {
                            s.open_settings();
                            tx.instant();
                        })
                        .build(k)
                        .key("settings"),
                ),
        )
}

// The name is edited in place: the kit row swaps its label for a field bound to `s.rename`.
fn renaming_field(built: SidebarRow, s: &Screen, renaming: bool) -> SidebarRow {
    if !renaming {
        return built;
    }

    built.renaming(
        &s.rename,
        |s: &mut Screen| &mut s.rename,
        |s: &mut Screen, _: &mut Tx| s.commit_rename(),
        |s: &mut Screen, _: &mut Tx| s.cancel_rename(),
    )
}

// The head of the tree: the brand, then the three marks that make a row or close every folder.
fn header(k: &Kit) -> El {
    let glyph = |mark: &'static rune::Icon, name: Message, chord: Option<Action>| {
        let label = match chord {
            Some(action) => words::text(Message::WithChord {
                message: Box::new(name),
                chord: action.printed(),
            })
            .into_owned(),
            None => words::text(name).into_owned(),
        };
        let mut button = IconButton::new(mark)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Small)
            .label(label);

        if let Some(spec) = chord.map(Action::spec) {
            button = button.shortcut(spec);
        }

        button
    };
    let new_document = glyph(
        &marks::FILE_PLUS,
        Message::NewDocument,
        Some(Action::NewDocument),
    )
    .on_press(|s: &mut Screen| {
        let parent = s.create_parent();
        s.new_document(parent)
    })
    .build(k)
    .key("new-document");
    let new_folder = glyph(
        &marks::FOLDER_PLUS,
        Message::NewFolder,
        Some(Action::NewFolder),
    )
    .on_press(|s: &mut Screen| {
        let parent = s.create_parent();
        s.new_folder(parent)
    })
    .build(k)
    .key("new-folder");
    row()
        .key("sidebar-header")
        .w_full()
        .h(theme::space::XXXL)
        .px(space::XS)
        .items_center()
        .justify_between()
        // The head of the tree takes a carry: a drop here lands above the first row.
        .on_pointer_move_local(|s: &mut Screen, _: rune::PointerEvent, _: &mut Tx| {
            // A folder lands at the level itself, a document above the first document.
            let head = match s.carrying_folder() {
                true => Some(Drop::Root),
                false => s.head_of(None, s.carried().as_ref()),
            };

            if let Some(head) = head {
                s.aim_past(head);
            }
        })
        .child(
            // The brand stands on the tree's mark column, so the head and the first row agree.
            text(BRAND)
                .font(rune::TextStyle {
                    weight: 600.0,
                    ..k.ty.ui
                })
                .color(k.c.text_base)
                .ml(space::XS),
        )
        .child(
            row()
                .key("makers")
                .items_center()
                .gap(space::XXS)
                .children([new_document, new_folder]),
        )
}

fn live(s: &Screen, k: &Kit) -> El {
    let (message, color) = match s.live {
        // A room that is opening, or already open, says nothing.
        crate::sync::Live::Opening | crate::sync::Live::Open => return el(),
        crate::sync::Live::Waiting => (Message::Reconnecting, k.c.text_muted),
        crate::sync::Live::Refused => (Message::RoomRefused, k.c.danger.fg),
    };

    text(words::text(message).into_owned())
        .font(k.ty.small)
        .color(color)
        .px(space::SM)
        .max_lines(2)
}

// The room past the last row, so a row can be carried to the foot of the list. It paints
// nothing: a fill of its own would stack a translucent token over the panel's.
fn tail() -> El {
    el().key("tail")
        .w_full()
        .h(theme::ROW_HEIGHT * TAIL_ROWS)
        .on_pointer_move_local(move |s: &mut Screen, _: rune::PointerEvent, _: &mut Tx| {
            if s.drag.is_some() {
                s.aim_past(Drop::Root);
            }
        })
}

// The drop line takes a row of its own, so no guide can paint over it, and starts at its level.
fn drop_line(k: &Kit, depth: usize) -> El {
    let indent = theme::space::XS + depth as f32 * theme::INDENT;

    el().key(format!("drop-line/{depth}"))
        .w_full()
        .h(stroke::MARKER)
        .pl(indent)
        .pb(stroke::MARKER)
        .child(el().w_full().h(stroke::MARKER).fill(k.c.text_accent))
}

fn press(s: &mut Screen, row: &Row) {
    // A name is saved when the person moves on, not only on Enter.
    if s.renaming.as_ref().is_some_and(|renaming| renaming != row) {
        s.commit_rename();
    }

    s.select(row);

    match row {
        Row::Folder(id) => s.toggle(id),
        Row::Document(id) => s.open_document(id.clone()),
    }
}

// The carried row follows the pointer, and the release decides where it lands.
fn carry(built: El, row: &Row) -> El {
    built.on_drag({
        let row = row.clone();

        move |s: &mut Screen, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => s.press(&row),
            Phase::Move => s.carry_now(),
            Phase::Up => {
                if !d.cancelled() {
                    s.release();
                } else {
                    s.drag = None;
                    s.holding = None;
                    s.dwell = None;
                }

                tx.instant();
            }
        }
    })
}

// A right press opens the row's menu where the pointer is.
fn row_menu(built: El, row: &Row) -> El {
    built.on_secondary_press({
        let row = row.clone();

        move |s: &mut Screen, at: PointerPress, tx: &mut Tx| {
            s.select(&row);
            let menu = menu(&row);

            tx.popup_menu(menu, at, {
                let row = row.clone();

                move |s: &mut Screen, picked: Option<&str>, tx: &mut Tx| pick(s, &row, picked, tx)
            });
        }
    })
}

fn menu(row: &Row) -> PopupMenu {
    let item = |action: Action, label: Message| {
        let mut item = PopupItem::new(id_of(action), words::text(label).into_owned());

        if let Ok(shortcut) = action.spec().parse() {
            item = item.key_equivalent(shortcut);
        }

        item
    };
    let mut menu = PopupMenu::new();

    // A folder makes its own children: the row under the pointer names the place.
    if matches!(row, Row::Folder(_)) {
        menu = menu
            .item(item(Action::NewFolder, Message::NewFolder))
            .item(item(Action::NewDocument, Message::NewDocument))
            .separator();
    }

    menu.item(item(Action::Rename, Message::Rename))
        .separator()
        .item(item(Action::Delete, Message::Delete))
}

fn id_of(action: Action) -> &'static str {
    match action {
        Action::NewFolder => "new-folder",
        Action::NewDocument => "new-document",
        Action::Rename => "rename",
        Action::Delete => "delete",
    }
}

fn pick(s: &mut Screen, row: &Row, picked: Option<&str>, tx: &mut Tx) {
    let action = Action::ALL
        .into_iter()
        .find(|action| Some(id_of(*action)) == picked);

    match action {
        Some(Action::NewFolder) => {
            let inside = match row {
                Row::Folder(id) => Some(id.clone()),
                Row::Document(_) => s.create_parent(),
            };
            s.new_folder(inside);
        }
        Some(Action::NewDocument) => {
            let inside = match row {
                Row::Folder(id) => Some(id.clone()),
                Row::Document(_) => s.create_parent(),
            };
            s.new_document(inside);
        }
        Some(Action::Rename) => s.start_rename(row),
        Some(Action::Delete) => ask_delete(s, row),
        None => {}
    }

    tx.instant();
}

/// The confirm for a delete, drawn over the window: a press outside or Escape calls it off.
pub fn confirm(confirm: &Confirm, k: &Kit, layer: &mut Vec<El>) {
    let cancel = Button::new(words::text(Message::Cancel).into_owned())
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut Screen| s.cancel_delete())
        .build(k)
        .key("cancel-delete");
    let remove = Button::new(words::text(Message::Delete).into_owned())
        .variant(ButtonVariant::Danger)
        .on_press(|s: &mut Screen| s.delete_confirmed())
        .build(k)
        .key("confirm-delete");
    let footer = row()
        .w_full()
        .gap(space::SM)
        .justify_end()
        .children([cancel, remove]);
    let mut dialog = Dialog::new("delete", confirm.title.clone())
        .open(true)
        .fit()
        .width(theme::DIALOG)
        .body_padded(true)
        .footer(footer)
        .on_close(|s: &mut Screen| s.cancel_delete())
        .child(
            text(words::text(Message::Irreversible).into_owned())
                .font(k.ty.small)
                .color(k.c.text_faint),
        );

    if let Some(detail) = &confirm.detail {
        dialog = dialog.child(text(detail.clone()).font(k.ty.small).color(k.c.text_muted));
    }

    dialog.build(k, layer);
}

/// The menu and the chord both ask, so the confirm is built in one place.
pub fn ask_delete(s: &mut Screen, row: &Row) {
    let Some(name) = s.name_of(row) else {
        return;
    };
    let title = words::text(Message::DeleteTitle { name }).into_owned();
    let detail = detail_for(s, row).map(|message| words::text(message).into_owned());

    s.ask_delete(row.clone(), title, detail);
}

// A closed folder hides what it holds, so a folder says how much goes with it.
fn detail_for(s: &Screen, row: &Row) -> Option<Message> {
    match row {
        Row::Folder(id) => Some(match s.documents_under(id) {
            0 => Message::DeleteFolder,
            count => Message::DeleteFolderDocuments { count },
        }),
        Row::Document(_) => None,
    }
}
