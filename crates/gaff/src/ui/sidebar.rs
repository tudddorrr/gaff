use std::borrow::Cow;

use freya::animation::*;
use freya::icons;
use freya::prelude::*;

use crate::http::{Document, Folder};
use crate::ids::FolderId;
use crate::keys::Action;
use crate::sync::Live;
use crate::text::{BRAND, Message, text};
use crate::theme::{self, PaletteTheme, font, radius, space, stroke, use_palette};
use crate::ui::{self, Child, Drop, Line, Release, Row, Screen, write};

const LIST_FOOT: f32 = space::SM;
const DIALOG_WIDTH: f32 = 320.;
const MARK_BOX: f32 = space::LG;
const MARK_GLYPH: f32 = font::SM;
const MARK_GAP: f32 = space::XS + space::XXS;
// The row's own left inset, so the brand and a mark sit on the same line.
const MARK_INK: f32 = space::XS;
// The air a mark keeps on its left, at every level, so a folder never crowds the guide.
const MARK_INSET: f32 = space::XS;
const NAME_HEIGHT: f32 = 24.;
const SLIDE_MS: u64 = 180;
const ICON_GLYPH: f32 = space::LG;
const ICON_BOX: f32 = space::XL;
// One width for every row menu, so the chord column lands in the same place each time.
// The menu takes the same room as before the padding, so the hover keeps its inset.
const MENU_WIDTH: f32 = 216.;
// The room a chord takes, wide enough for the longest one on any platform.
const CHORD_BOX: f32 = 84.;
const NAME_BOX: f32 = MENU_WIDTH - MARK_BOX - space::SM - CHORD_BOX;
// A menu row keeps the same padding on both axes, so a hover holds its words evenly.
const ITEM_PADDING: f32 = space::SM;
const ITEM_BOX: f32 = MENU_WIDTH + ITEM_PADDING * 2.;
// The room past the last row is two rows deep, so a carry to the foot of the list is easy to land.
const TAIL_ROWS: f32 = 2.;

pub fn sidebar(screen: &Screen) -> Element {
    let screen = screen.clone();
    let palette = use_palette();
    let mut listed = Vec::new();
    let slide = use_animation_with_dependencies(&screen.shift.read().clone(), |conf, shift| {
        conf.on_change(OnChange::Rerun);

        match shift {
            Some((_, from)) => AnimNum::new(*from, 0.).time(SLIDE_MS).ease(Ease::Out),
            None => AnimNum::new(0., 0.),
        }
    });
    let shift = screen
        .shift
        .read()
        .as_ref()
        .map(|(row, _)| row.clone())
        .map(|row| (row, slide.read().value()));

    let (at, of) = match guide_row(&screen) {
        Some(row) => path_of(&screen, &row),
        None => (None, Vec::new()),
    };
    let line = screen
        .drag
        .read()
        .as_ref()
        .and_then(|drag| drag.drop.as_ref())
        .and_then(|drop| screen.line_of(drop));

    // A row open for typing owns the keyboard. Once the keyboard moves on, the row goes back.
    let field = use_a11y();
    let focus = use_focus(field);
    // The row that has held the keyboard. A field starts a frame behind its own focus.
    let mut held: State<Option<Row>> = use_state(|| None);

    use_side_effect({
        let screen = screen.clone();

        move || {
            let Some(row) = screen.renaming.read().clone() else {
                if held.read().is_some() {
                    held.set(None);
                }

                return;
            };

            if focus().is_focused() {
                if held.read().as_ref() != Some(&row) {
                    held.set(Some(row));
                }

                return;
            }

            if held.read().as_ref() == Some(&row) {
                screen.cancel_rename();
            }
        }
    });

    let mut tree = Tree {
        screen: &screen,
        branch: screen.branch_rows(),
        line: line.clone(),
        field,
        shift,
        walk: Walk {
            index: 0,
            path: Vec::new(),
            hovered: at,
            of,
        },
        tail: None,
    };

    rows(&mut tree, None, 0, &mut listed);

    if let Some(last_row) = tree.tail.clone() {
        listed.push(tail(&screen, last_row));
    }

    // A drop at the head of the tree draws above the first row.
    if let Some(line) = &line
        && line.under.is_none()
    {
        listed.insert(0, drop_line(line.depth));
    }

    rect()
        .width(Size::fill())
        .height(Size::fill())
        // Flex, so the tree takes the leftover height and the room's line keeps its own at the foot.
        .content(Content::flex())
        .background(palette.raised)
        // One line, on the side the pane sits, so a drag has an edge to read.
        .border(
            Border::new()
                .width(BorderWidth {
                    right: stroke::HAIRLINE,
                    ..Default::default()
                })
                .fill(palette.hairline),
        )
        .padding(space::MD)
        .spacing(space::XS)
        .on_pointer_leave({
            let screen = screen.clone();

            move |_| write(screen.drag, None)
        })
        .on_mouse_up(ui::release_anywhere(&screen))
        .child(header(&screen))
        .child(notice(&screen))
        .child(
            // A scroll view always fills, so this box takes the flex and leaves the foot its height.
            rect().width(Size::fill()).height(Size::flex(1.)).child(
                ScrollView::new().expanded().show_scrollbar(true).child(
                    rect()
                        .width(Size::fill())
                        .padding((0., 0., LIST_FOOT, 0.))
                        .children(listed)
                        .into_element(),
                ),
            ),
        )
        .child(live(&screen))
        .into_element()
}

// The room's state sits at the foot of the tree, out of the way of the text.
fn live(screen: &Screen) -> Element {
    let palette = use_palette();
    let (message, color) = match *screen.live.read() {
        Live::Open => return rect().into_element(),
        Live::Waiting => (Message::Reconnecting, palette.muted),
        Live::Refused => (Message::RoomRefused, palette.danger),
    };

    label()
        .caption()
        .color(color)
        .max_lines(3)
        .text(text(message))
        .into_element()
}

fn header(screen: &Screen) -> Element {
    let screen = screen.clone();
    let over_header = {
        let screen = screen.clone();

        move |event: Event<PointerEventData>| {
            let head = match screen.carrying_folder() {
                true => Some(Drop::Root),
                false => screen.head_of(None, screen.carried().as_ref()),
            };
            let Some(head) = head else {
                return;
            };
            let at = event.data().global_location();

            screen.carry_past(head, (at.x, at.y));
        }
    };
    let let_go = ui::release_anywhere(&screen);
    let new_folder = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| {
            screen.commit_rename();
            screen.new_folder(screen.create_parent());
        }
    };
    let new_document = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| {
            screen.commit_rename();
            screen.new_document(screen.create_parent());
        }
    };
    let collapse_all = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| {
            screen.commit_rename();
            screen.collapse_all();
        }
    };
    let settings = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.open_settings()
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(theme::BAR_HEIGHT))
        .main_align(Alignment::SpaceBetween)
        .cross_align(Alignment::Center)
        .padding((0., 0., 0., MARK_INK))
        .on_pointer_move(over_header)
        .on_mouse_up(let_go)
        .child(label().body().theme_color().text(BRAND).into_element())
        .child(
            rect()
                .horizontal()
                .spacing(space::XS)
                .child(glyph(
                    "file-plus",
                    icons::lucide::file_plus(),
                    hinted(Action::NewDocument),
                    new_document,
                ))
                .child(glyph(
                    "folder-plus",
                    icons::lucide::folder_plus(),
                    hinted(Action::NewFolder),
                    new_folder,
                ))
                .child(glyph(
                    "chevrons-down-up",
                    icons::lucide::chevrons_down_up(),
                    Message::CollapseAll,
                    collapse_all,
                ))
                .child(glyph(
                    "settings",
                    icons::lucide::settings(),
                    Message::Settings,
                    settings,
                ))
                .into_element(),
        )
        .into_element()
}

// A small icon button in the tree. Its header and its notice draw one, so both read the same.
pub(crate) fn glyph(
    name: &'static str,
    bytes: Bytes,
    hint: Message,
    press: impl FnMut(Event<PressEventData>) + 'static,
) -> Element {
    let palette = use_palette();

    rect()
        .width(Size::px(ICON_BOX))
        .height(Size::px(ICON_BOX))
        .center()
        .corner_radius(radius::SM)
        .cursor(CursorIcon::Pointer)
        .a11y_alt(text(hint).into_owned())
        .child(icon(name, bytes, ICON_GLYPH, palette.muted))
        .on_press(press)
        .into_element()
}

// An icon is a quiet mark: the caller names its colour and its size.
fn icon(name: &'static str, bytes: Bytes, size: f32, color: Color) -> impl IntoElement {
    SvgViewer::new((name, bytes))
        .color(color)
        .width(Size::px(size))
        .height(Size::px(size))
}

// A row names its kind by shape, so a folder and a document read apart at a glance. The settings
// rail takes this mark too, so a name starts at one x wherever a row stands.
pub(crate) fn mark(name: &'static str, bytes: Bytes) -> Rect {
    let palette = use_palette();

    rect()
        .width(Size::px(MARK_BOX))
        .height(Size::px(MARK_BOX))
        .margin((0., MARK_GAP, 0., MARK_INSET))
        .center()
        .child(icon(name, bytes, MARK_GLYPH, palette.muted))
}

// A folder that holds what is in sight shows an open mark, so the shape agrees with the chevron.
fn folder_mark(open: bool) -> Element {
    let (name, bytes) = match open {
        true => ("folder-open", icons::lucide::folder_open()),
        false => ("folder", icons::lucide::folder()),
    };

    mark(name, bytes).into_element()
}

fn document_mark() -> Element {
    mark("file-text", icons::lucide::file_text()).into_element()
}

// A failure sits above the tree, says what it was, and offers the same request again.
fn notice(screen: &Screen) -> Element {
    let Some(message) = screen.notice.read().clone() else {
        return rect().width(Size::fill()).into_element();
    };

    let retry = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| {
            let screen = screen.clone();

            spawn_in_window(async move { screen.refresh().await });
        }
    };
    let dismiss = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| write(screen.notice, None)
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .padding((space::XS, 0., space::XS, 0.))
        .spacing(space::SM)
        .cross_align(Alignment::Center)
        .child(
            label()
                .caption()
                .theme_color()
                .max_lines(2)
                .text(message)
                .into_element(),
        )
        .child(
            Button::new()
                .compact()
                .child(label().caption().text(text(Message::Retry)))
                .on_press(retry)
                .into_element(),
        )
        .child(glyph(
            "dismiss",
            icons::lucide::x(),
            Message::Dismiss,
            dismiss,
        ))
        .into_element()
}

/// The confirm for a delete, drawn over the window: a click outside or Escape calls it off.
pub fn dialog(screen: &Screen) -> Option<Element> {
    let pending = screen.confirm.read().clone()?;
    let palette = use_palette();
    let cancel = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.cancel_delete()
    };
    let background_cancel = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.cancel_delete()
    };
    let keys = {
        let screen = screen.clone();

        move |event: Event<KeyboardEventData>| {
            if event.key == Key::Named(NamedKey::Escape) {
                screen.cancel_delete();
            }
        }
    };
    let remove = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.delete_confirmed()
    };
    let card = rect()
        .width(Size::px(DIALOG_WIDTH))
        .corner_radius(radius::MD)
        .background(palette.raised)
        .border(Border::new().width(stroke::HAIRLINE).fill(palette.hairline))
        .padding(space::LG)
        .spacing(space::MD)
        .a11y_role(AccessibilityRole::Dialog)
        .a11y_auto_focus(true)
        .on_key_down(keys)
        .child(
            label()
                .body()
                .theme_color()
                .max_lines(2)
                .text(pending.title),
        )
        .children(pending.detail.map(|detail| {
            label()
                .caption()
                .color(palette.muted)
                .max_lines(3)
                .text(detail)
                .into_element()
        }))
        .child(
            label()
                .caption()
                .color(palette.muted)
                .text(text(Message::Irreversible)),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::End)
                .spacing(space::SM)
                .child(
                    Button::new()
                        .child(text(Message::Cancel).into_owned())
                        .on_press(cancel),
                )
                .child(
                    Button::new()
                        .filled()
                        .child(text(Message::Delete).into_owned())
                        .on_press(remove),
                ),
        );

    Some(
        rect()
            .layer(Layer::Overlay)
            .position(Position::new_global())
            .child(PopupBackground::new(
                card.into_element(),
                background_cancel,
                palette.scrim,
            ))
            .into_element(),
    )
}

/// Where the walk stands, so a guide runs from an ancestor down to the hovered row.
struct Walk {
    index: usize,
    path: Vec<Row>,
    hovered: Option<usize>,
    of: Vec<Row>,
}

impl Walk {
    fn guides(&self, depth: usize) -> Vec<bool> {
        let Some(hovered) = self.hovered else {
            return vec![false; depth];
        };

        (0..depth)
            .map(|level| self.index <= hovered && self.of.get(level) == self.path.get(level))
            .collect()
    }
}

/// What the walk carries down the tree: the screen, the press state, and where the pointer is.
/// What every row needs from the walk: the press state, the slide, the guides and the drop branch.
struct RowCtx<'a> {
    shift: &'a Option<(Row, f32)>,
    guides: &'a [bool],
    branch: &'a [Row],
    field: AccessibilityId,
}

struct Tree<'a> {
    screen: &'a Screen,
    branch: Vec<Row>,
    line: Option<Line>,
    shift: Option<(Row, f32)>,
    walk: Walk,
    tail: Option<Row>,
    field: AccessibilityId,
}

fn rows(tree: &mut Tree, parent: Option<&FolderId>, depth: usize, out: &mut Vec<Element>) {
    for child in tree.screen.children(parent) {
        let row = child.row();
        let guides = tree.walk.guides(depth);
        let ctx = RowCtx {
            shift: &tree.shift,
            guides: &guides,
            branch: &tree.branch,
            field: tree.field,
        };

        tree.walk.index += 1;

        match &child {
            Child::Folder(folder) => out.push(folder_row(
                tree.screen,
                folder,
                depth,
                tree.screen.is_expanded(&folder.id),
                &ctx,
            )),
            Child::Document(document) => out.push(document_row(tree.screen, document, depth, &ctx)),
        }

        // The line sits under the row it follows, before any of that row's children.
        if let Some(line) = &tree.line
            && line.under.as_ref() == Some(&row)
        {
            out.push(drop_line(line.depth));
        }

        if let Child::Folder(folder) = &child
            && tree.screen.is_expanded(&folder.id)
        {
            tree.walk.path.push(row.clone());
            rows(tree, Some(&folder.id), depth + 1, out);
            tree.walk.path.pop();
        }

        tree.tail = Some(row);
    }
}

/// The row's ancestors and the place it holds, so guides know where the pointer stands.
fn path_of(screen: &Screen, wanted: &Row) -> (Option<usize>, Vec<Row>) {
    fn walk(
        screen: &Screen,
        parent: Option<&FolderId>,
        path: &mut Vec<Row>,
        seen: &mut usize,
        wanted: &Row,
    ) -> Option<usize> {
        for child in screen.children(parent) {
            let row = child.row();

            if &row == wanted {
                return Some(*seen);
            }

            *seen += 1;

            if let Child::Folder(folder) = &child
                && screen.is_expanded(&folder.id)
            {
                path.push(row);

                if let Some(found) = walk(screen, Some(&folder.id), path, seen, wanted) {
                    return Some(found);
                }

                path.pop();
            }
        }

        None
    }

    let mut path = Vec::new();
    let mut seen = 0;
    let at = walk(screen, None, &mut path, &mut seen, wanted);

    (at, path)
}

fn folder_row(screen: &Screen, folder: &Folder, depth: usize, open: bool, ctx: &RowCtx) -> Element {
    let RowCtx {
        shift,
        guides,
        branch,
        field,
    } = ctx;
    let screen = screen.clone();
    let row = Row::Folder(folder.id.clone());
    let shown = folder.name.clone();
    let renaming = screen.renaming.read().as_ref() == Some(&row);
    let menu = row_menu(&screen, &row);
    let name = folder.name.clone();
    let row_content = content(&screen, *field, renaming, shown, &name);

    let left = gutters(depth, guides);

    let body = rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(theme::ROW_HEIGHT))
        .cross_align(Alignment::Center)
        .children(
            left.into_iter()
                .chain([folder_mark(open), row_content])
                .collect::<Vec<_>>(),
        )
        .into_element();

    let slide = slid(shift, &row).unwrap_or_default();

    row_shell(&screen, &row, body, slide != 0., branch)
        .offset_y(slide)
        .cursor(grip(&screen, &row))
        .on_pointer_enter(hover_in(&screen, &row))
        .on_pointer_leave(hover_out(&screen, &row))
        .on_pointer_down(pointer_down(&screen, &row, menu))
        .on_pointer_move(moved(&screen, &row, true))
        .on_mouse_up(mouse_up(&screen, row.clone()))
        .into_element()
}

fn document_row(screen: &Screen, document: &Document, depth: usize, ctx: &RowCtx) -> Element {
    let RowCtx {
        shift,
        guides,
        branch,
        field,
    } = ctx;
    let screen = screen.clone();
    let row = Row::Document(document.id.clone());
    let renaming = screen.renaming.read().as_ref() == Some(&row);
    let menu = row_menu(&screen, &row);
    let title = document.title.clone();
    let row_content = content(&screen, *field, renaming, title.clone(), &title);

    let left = gutters(depth, guides);

    let body = rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(theme::ROW_HEIGHT))
        .cross_align(Alignment::Center)
        .children(
            left.into_iter()
                .chain([document_mark(), row_content])
                .collect::<Vec<_>>(),
        )
        .into_element();

    let slide = slid(shift, &row).unwrap_or_default();

    row_shell(&screen, &row, body, slide != 0., branch)
        .offset_y(slide)
        .cursor(grip(&screen, &row))
        .on_pointer_enter(hover_in(&screen, &row))
        .on_pointer_leave(hover_out(&screen, &row))
        .on_pointer_down(pointer_down(&screen, &row, menu))
        .on_pointer_move(moved(&screen, &row, false))
        .on_mouse_up(mouse_up(&screen, row.clone()))
        .into_element()
}

// An open hand says the row can be picked up; a closed one says it is held.
// The nesting guides belong to the row the next drop would touch, or the row under the pointer.
fn guide_row(screen: &Screen) -> Option<Row> {
    if let Some(drag) = screen.drag.read().as_ref() {
        return match &drag.drop {
            Some(Drop::Before(row) | Drop::After(row)) => Some(row.clone()),
            _ => None,
        };
    }

    screen.hovered.read().clone()
}

fn grip(screen: &Screen, row: &Row) -> CursorIcon {
    let held = screen
        .drag
        .read()
        .as_ref()
        .is_some_and(|drag| &drag.row == row);

    if held {
        CursorIcon::Grabbing
    } else {
        CursorIcon::Grab
    }
}

fn hover_in(screen: &Screen, row: &Row) -> impl FnMut(Event<PointerEventData>) + 'static {
    let screen = screen.clone();
    let row = row.clone();

    move |_| screen.hover(&row)
}

fn hover_out(screen: &Screen, row: &Row) -> impl FnMut(Event<PointerEventData>) + 'static {
    let screen = screen.clone();
    let row = row.clone();

    move |_| screen.unhover(&row)
}

// The row that just moved starts where it sat and slides into its new place.
fn slid(shift: &Option<(Row, f32)>, row: &Row) -> Option<f32> {
    match shift {
        Some((moved, from)) if moved == row => Some(*from),
        _ => None,
    }
}

/// The open document, or the folder a carried row would land in.
// What a row is painted with: the mark of the row in hand, or the whole of a folder that would take it.
fn fill(screen: &Screen, row: &Row) -> Fill {
    let palette = use_palette();

    if screen.renaming.read().as_ref() == Some(row) {
        return Color::TRANSPARENT.into();
    }

    if screen.in_branch(row) {
        return palette.accent_soft.into();
    }

    if screen.selected.read().as_ref() == Some(row) {
        return palette.selected.into();
    }

    Color::TRANSPARENT.into()
}

// The branch reads as one block, so only its two ends are rounded.
fn corners(row: &Row, branch: &[Row]) -> CornerRadius {
    let first = branch.first() == Some(row);
    let last = branch.last() == Some(row);

    match (first, last) {
        (true, true) => CornerRadius::new_all(radius::SM),
        (true, false) => CornerRadius::new(radius::SM, radius::SM, 0., 0.),
        (false, true) => CornerRadius::new(0., 0., radius::SM, radius::SM),
        (false, false) if branch.contains(row) => CornerRadius::new_all(0.),
        _ => CornerRadius::new_all(radius::SM),
    }
}

// A guide runs under each chevron that holds the row, so the nesting reads without counting pixels.
fn gutters(depth: usize, guides: &[bool]) -> Vec<Element> {
    let palette = use_palette();
    let mut parts = Vec::new();
    let mut at = 0.;

    for level in 0..depth {
        // A spine runs under the mark it hangs from, inside that level's band.
        let spine = level as f32 * theme::INDENT + MARK_INSET + MARK_BOX / 2.;

        if spine > at {
            parts.push(space_of(spine - at));
        }

        let paint: Fill = if guides.get(level).copied().unwrap_or_default() {
            palette.guide.into()
        } else {
            Color::TRANSPARENT.into()
        };

        parts.push(
            rect()
                .width(Size::px(stroke::HAIRLINE))
                .height(Size::px(theme::ROW_HEIGHT))
                .background(paint)
                .into_element(),
        );
        at = spine + stroke::HAIRLINE;
    }

    let end = depth as f32 * theme::INDENT;

    if end > at {
        parts.push(space_of(end - at));
    }

    parts
}

fn space_of(width: f32) -> Element {
    rect().width(Size::px(width)).into_element()
}

// A document sits under the name of the folder that holds it, past the room its chevron takes.
// A root document takes the same room, so the two kinds share a mark column.
fn row_shell(screen: &Screen, row: &Row, body: Element, slides: bool, branch: &[Row]) -> Rect {
    // A row in flight covers what it passes over; the rest only paint when they hold a mark.
    let paint = fill(screen, row);
    let background: Fill = if paint == Color::TRANSPARENT.into() && slides {
        use_palette().raised.into()
    } else {
        paint
    };

    rect()
        .width(Size::fill())
        .height(Size::px(theme::ROW_HEIGHT))
        .padding((0., 0., 0., space::XXS))
        .corner_radius(corners(row, branch))
        .background(background)
        .child(body)
}

// The drop line takes a row of its own, so no guide can paint over it, and starts at its level.
fn drop_line(depth: usize) -> Element {
    let indent = depth as f32 * theme::INDENT + MARK_INK;
    let marker = use_palette().marker;

    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(stroke::MARKER))
        .child(
            rect()
                .width(Size::px(indent))
                .height(Size::px(stroke::MARKER))
                .into_element(),
        )
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(stroke::MARKER))
                .background(marker)
                .into_element(),
        )
        .into_element()
}

fn content(
    screen: &Screen,
    field: AccessibilityId,
    renaming: bool,
    shown: String,
    hint: &str,
) -> Element {
    if !renaming {
        return label()
            .theme_color()
            .body()
            .max_lines(1)
            .text(shown)
            .into_element();
    }

    let screen = screen.clone();
    let value = screen.renaming_text;
    let submit = {
        let screen = screen.clone();

        move |_: String| screen.commit_rename()
    };
    // The row also acts on Enter, and this field owns the keystroke that names it.
    let keys = move |event: Event<KeyboardEventData>| {
        event.stop_propagation();

        if event.key == Key::Named(NamedKey::Escape) {
            screen.cancel_rename();
        }

        true
    };

    // The field shows the name it edits, so it takes the row's type from the box around it.
    rect()
        .width(Size::fill())
        .height(Size::px(NAME_HEIGHT))
        .font_size(theme::body_size())
        .child(
            Input::new(value)
                .a11y_id(field)
                .auto_focus(true)
                .width(Size::fill())
                .height(Size::fill())
                .placeholder(hint.to_string())
                .on_submit(submit)
                .on_pre_key_down(keys),
        )
        .into_element()
}

// The room past the last row, so a row can be carried to the foot of the list.
fn tail(screen: &Screen, row: Row) -> Element {
    let landing = row.clone();
    let moved = {
        let screen = screen.clone();

        move |event: Event<PointerEventData>| {
            let at = event.data().global_location();

            screen.carry_past(Drop::After(landing.clone()), (at.x, at.y));
        }
    };
    let up = {
        let screen = screen.clone();

        move |_: Event<MouseEventData>| {
            screen.release(None);
        }
    };

    rect()
        .width(Size::fill())
        .height(Size::px(theme::ROW_HEIGHT * TAIL_ROWS))
        .on_pointer_move(moved)
        .on_mouse_up(up)
        .into_element()
}

// The row under the pointer names the landing, from where the pointer sits inside it.
fn moved(
    screen: &Screen,
    row: &Row,
    folder: bool,
) -> impl FnMut(Event<PointerEventData>) + 'static + Clone {
    let screen = screen.clone();
    let row = row.clone();

    move |event: Event<PointerEventData>| {
        let Some(inside) = inner(&event) else {
            return;
        };
        let at = event.data().global_location();
        let drop = screen.band(&row, folder, inside);

        screen.carry(&row, drop, (at.x, at.y));
    }
}

fn inner(event: &Event<PointerEventData>) -> Option<f64> {
    match event.data() {
        PointerEventData::Mouse(mouse) => Some(mouse.element_location.y),
        PointerEventData::Touch(_) => None,
    }
}

// One pointer-down handler: the left button takes hold of the row, the right one opens its menu.
fn pointer_down(
    screen: &Screen,
    row: &Row,
    menu: Menu,
) -> impl FnMut(Event<PointerEventData>) + 'static {
    let screen = screen.clone();
    let row = row.clone();

    move |event: Event<PointerEventData>| {
        if let PointerEventData::Mouse(mouse) = event.data()
            && mouse.button == Some(MouseButton::Right)
        {
            screen.commit_rename();
            screen.select(&row);
            ContextMenu::open_from_down(menu.clone());

            return;
        }

        let at = event.data().global_location();

        screen.press(&row, (at.x, at.y));
    }
}

// A release either ends a carry or counts as a click, never both.
fn mouse_up(screen: &Screen, row: Row) -> impl FnMut(Event<MouseEventData>) + 'static {
    let screen = screen.clone();

    move |_| {
        let outcome = screen.release(Some(&row));

        if outcome == Release::Click {
            click(&screen, &row);
        }
    }
}

fn click(screen: &Screen, row: &Row) {
    // A name is saved when the person moves on, not only on Enter.
    if screen
        .renaming
        .read()
        .as_ref()
        .is_some_and(|renaming| renaming != row)
    {
        screen.commit_rename();
    }

    screen.select(row);

    match row {
        Row::Folder(id) => screen.toggle(id),
        Row::Document(id) => screen.open_document(id.clone()),
    }
}

fn row_menu(screen: &Screen, row: &Row) -> Menu {
    let palette = use_palette();
    let mut menu = Menu::new();

    // A folder makes its own children: the row under the pointer names the place.
    if let Row::Folder(id) = row {
        let inside_folder = id.clone();
        let inside_document = id.clone();
        let for_folder = screen.clone();
        let for_document = screen.clone();

        menu = menu
            .child(menu_row(Action::NewFolder, &palette, move |_| {
                for_folder.new_folder(Some(inside_folder.clone()));
                ContextMenu::close();
            }))
            .child(menu_row(Action::NewDocument, &palette, move |_| {
                for_document.new_document(Some(inside_document.clone()));
                ContextMenu::close();
            }));
    }

    let screen_here = screen.clone();
    let row_here = row.clone();

    menu.child(menu_row(
        Action::Rename,
        &palette,
        rename_handler(screen, row),
    ))
    .child(separator(&palette))
    .child(menu_row(Action::Delete, &palette, move |_| {
        ask_delete(&screen_here, &row_here);
        ContextMenu::close();
    }))
}

// One menu row: mark, name, then the chord pushed to the right edge.
fn menu_row(
    action: Action,
    palette: &PaletteTheme,
    press: impl FnMut(Event<PressEventData>) + 'static,
) -> MenuItem {
    let chord = action.chord();
    let color = tone(action, palette);

    MenuItem::new()
        .padding(Gaps::new_all(ITEM_PADDING))
        .on_press(press)
        .child(
            rect()
                .horizontal()
                .width(Size::px(MENU_WIDTH))
                .cross_align(Alignment::Center)
                .child(action_mark(action, color))
                .child(rect().width(Size::px(space::SM)).into_element())
                .child(rect().width(Size::px(NAME_BOX)).child(names(action, color)))
                .child(
                    label()
                        .caption()
                        .color(color)
                        .width(Size::px(CHORD_BOX))
                        .text_align(TextAlign::End)
                        .max_lines(1)
                        .text(chord.glyph),
                ),
        )
}

// A mark stands in the same box as the rows, so the menu reads as part of the tree.
fn action_mark(action: Action, color: Color) -> Element {
    let (name, bytes) = match action {
        Action::NewFolder => ("folder-plus", icons::lucide::folder_plus()),
        Action::NewDocument => ("file-plus", icons::lucide::file_plus()),
        Action::Rename => ("pencil", icons::lucide::pencil()),
        Action::Delete => ("trash-2", icons::lucide::trash_2()),
    };

    rect()
        .width(Size::px(MARK_BOX))
        .height(Size::px(MARK_BOX))
        .center()
        .child(icon(name, bytes, MARK_GLYPH, color))
        .into_element()
}

// The one action with no undo stands in the danger colour.
fn tone(action: Action, palette: &PaletteTheme) -> Color {
    match action {
        Action::Delete => palette.danger,
        _ => palette.muted,
    }
}

fn words(action: Action) -> Message {
    match action {
        Action::NewFolder => Message::NewFolder,
        Action::NewDocument => Message::NewDocument,
        Action::Rename => Message::Rename,
        Action::Delete => Message::Delete,
    }
}

// A header icon names the chord the menu shows, so a reader hears the same key.
fn hinted(action: Action) -> Message {
    Message::WithChord {
        message: Box::new(words(action)),
        chord: action.chord().glyph,
    }
}

fn names(action: Action, color: Color) -> impl IntoElement {
    let label = label().body().max_lines(1).text(text(words(action)));

    if action == Action::Delete {
        return label.color(color).into_element();
    }

    label.theme_color().into_element()
}

// A hairline above Delete says the next action has no undo. It runs the width of a row, with air above and below.
fn separator(palette: &PaletteTheme) -> Element {
    rect()
        .width(Size::px(ITEM_BOX))
        .padding((space::SM, 0., space::SM, 0.))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(stroke::HAIRLINE))
                .background(palette.hairline),
        )
        .into_element()
}

fn rename_handler(screen: &Screen, row: &Row) -> impl FnMut(Event<PressEventData>) + 'static {
    let screen = screen.clone();
    let row = row.clone();

    move |_| {
        screen.start_rename(&row);
        ContextMenu::close();
    }
}

// The menu and the chord both ask, so the confirm is built in one place.
fn ask_delete(screen: &Screen, row: &Row) {
    let Some(name) = screen.name_of(row) else {
        return;
    };
    let title = text(Message::DeleteTitle { name }).into_owned();
    let detail = detail_for(screen, row).map(Cow::into_owned);

    screen.ask_delete(row.clone(), title, detail);
}

// A closed folder hides what it holds, so a folder says how much goes with it.
fn detail_for(screen: &Screen, row: &Row) -> Option<Cow<'static, str>> {
    match row {
        Row::Folder(id) => match screen.documents_under(id) {
            0 => Some(text(Message::DeleteFolder)),
            count => Some(text(Message::DeleteFolderDocuments { count })),
        },
        Row::Document(_) => None,
    }
}

/// The chords the menu shows, taken from the window while no menu is open.
pub(crate) fn keys(
    screen: &Screen,
    editing: AccessibilityId,
) -> impl FnMut(Event<KeyboardEventData>) + 'static {
    let screen = screen.clone();

    move |event: Event<KeyboardEventData>| {
        // A name field and the confirm own the keys they need.
        if screen.renaming.read().is_some() || screen.confirm.read().is_some() {
            return;
        }

        let taken = Action::ALL
            .into_iter()
            .find(|action| action.chord().holds(&event.key, event.modifiers));
        let Some(action) = taken else {
            return;
        };

        // A text field answers the delete key itself, so the row keeps its place there.
        if action == Action::Delete && editing.is_focused() {
            return;
        }

        ContextMenu::close();
        run(&screen, action);
    }
}

fn run(screen: &Screen, action: Action) {
    let selected = screen.selected.read().clone();

    match action {
        Action::NewFolder => screen.new_folder(screen.create_parent()),
        Action::NewDocument => screen.new_document(screen.create_parent()),
        Action::Rename => {
            if let Some(row) = selected {
                screen.start_rename(&row);
            }
        }
        Action::Delete => {
            if let Some(row) = selected {
                ask_delete(screen, &row);
            }
        }
    }
}
