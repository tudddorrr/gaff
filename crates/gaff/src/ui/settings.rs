use freya::icons;
use freya::prelude::*;

use crate::screen::Section;
use crate::text::{Message, text};
use crate::theme::{self, font, radius, space, stroke, use_palette};
use crate::ui::switch::{Choice, switch};
use crate::ui::{Screen, button};

// The rail holds the same width as the tree, so the window keeps its shape when settings open.
const RAIL: f32 = theme::SIDEBAR;
const BODY_WIDTH: f32 = 480.;
// One field: the inset all four sides share, so its text sits in the middle of its box.
const FIELD_PAD: f32 = space::MD;
const FIELD_LINE: f32 = space::XL;
// The rail's head and its rows share these, so a mark sits under the back arrow and a name under
// the word Settings.
const ROW_INSET: f32 = space::SM;
const MARK_GAP: f32 = space::XS + space::XXS;
const FIELD_HEIGHT: f32 = FIELD_LINE + FIELD_PAD * 2.;
const SECTION_MARK: f32 = space::LG;

/// The settings screen: a rail of pages on the left, and the chosen page on the right.
pub fn screen(screen: &Screen) -> Element {
    rect()
        .expanded()
        .horizontal()
        .child(rail(screen))
        .child(body(screen))
        .into_element()
}

fn rail(screen: &Screen) -> Element {
    let palette = use_palette();
    let back = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.close_settings()
    };

    rect()
        .width(Size::px(RAIL))
        .height(Size::fill())
        .background(palette.raised)
        // One line, on the side the body sits, so the rail reads as the tree does.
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
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .height(Size::px(theme::BAR_HEIGHT))
                .cross_align(Alignment::Center)
                .padding((0., ROW_INSET, 0., ROW_INSET))
                .spacing(MARK_GAP)
                .child(glyph(
                    "arrow-left",
                    icons::lucide::arrow_left(),
                    Message::Back,
                    back,
                ))
                .child(label().body().theme_color().text(text(Message::Settings)))
                .into_element(),
        )
        .children(Section::ALL.into_iter().map(|section| row(screen, section)))
        .into_element()
}

// A page row takes the tree's own shape: a mark, then its name, and grey for the row in force.
fn row(screen: &Screen, section: Section) -> Element {
    let palette = use_palette();
    let (name, icon, mark) = match section {
        Section::Agents => (Message::Agents, "bot", icons::lucide::bot()),
        Section::Appearance => (Message::Appearance, "palette", icons::lucide::palette()),
    };
    let shown = *screen.settings.read() == Some(section);
    let screen = screen.clone();
    let press = move |_: Event<PressEventData>| screen.show_section(section);

    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(theme::ROW_HEIGHT))
        .cross_align(Alignment::Center)
        .corner_radius(radius::SM)
        .cursor(CursorIcon::Pointer)
        .maybe(shown, |row| row.background(palette.selected))
        .padding((0., ROW_INSET, 0., ROW_INSET))
        .spacing(MARK_GAP)
        .child(
            SvgViewer::new((icon, mark))
                .color(palette.muted)
                .width(Size::px(SECTION_MARK))
                .height(Size::px(SECTION_MARK)),
        )
        .child(label().body().theme_color().text(text(name)))
        .on_press(press)
        .into_element()
}

fn body(screen: &Screen) -> Element {
    let section = screen.settings.read().unwrap_or(Section::Agents);

    rect()
        .width(Size::fill())
        .height(Size::fill())
        .padding(space::LG)
        .spacing(space::LG)
        .font_size(theme::body_size())
        .child(
            label()
                .font_size(font::XL)
                .theme_color()
                .text(text(match section {
                    Section::Agents => Message::Agents,
                    Section::Appearance => Message::Appearance,
                })),
        )
        .child(
            rect()
                .width(Size::px(BODY_WIDTH))
                .spacing(space::MD)
                .children(page(screen, section))
                .into_element(),
        )
        .into_element()
}

fn page(screen: &Screen, section: Section) -> Vec<Element> {
    match section {
        Section::Agents => agents(screen),
        Section::Appearance => appearance(screen),
    }
}

/// The agent a person runs on this device: what it is called, which model it calls, and its key.
fn agents(screen: &Screen) -> Vec<Element> {
    let palette = use_palette();
    let profile = screen.profile.read().clone();
    let save = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.save_agent()
    };
    let key_hint = match profile.is_some_and(|profile| profile.has_key) {
        true => Message::KeyStored,
        false => Message::KeyMissing,
    };

    vec![
        field(Message::Name, screen.agent_name, false),
        field(Message::Instructions, screen.agent_instructions, true),
        field(Message::Model, screen.agent_model, false),
        field(Message::BaseUrl, screen.agent_base, false),
        field(Message::ApiKey, screen.agent_key, false),
        rect()
            .width(Size::fill())
            .spacing(space::XS)
            .child(label().caption().color(palette.muted).text(text(key_hint)))
            .child(
                label()
                    .caption()
                    .color(palette.muted)
                    .text(text(Message::KeyOnDevice)),
            )
            .into_element(),
        rect()
            .horizontal()
            .width(Size::fill())
            .main_align(Alignment::End)
            .child(button::primary(Message::Save, save))
            .into_element(),
    ]
}

fn appearance(screen: &Screen) -> Vec<Element> {
    let opens_in_editor = *screen.opens_in_editor.read();

    vec![
        // A setting names itself on the left and its control sits on the right.
        rect()
            .horizontal()
            .width(Size::fill())
            .cross_align(Alignment::Center)
            .main_align(Alignment::SpaceBetween)
            .child(label().body().theme_color().text(text(Message::OpensOn)))
            .child(switch(
                [Choice::editor(), Choice::preview()],
                match opens_in_editor {
                    true => 0,
                    false => 1,
                },
                true,
                {
                    let screen = screen.clone();

                    move |pick| screen.set_opens_in_editor(pick == 0)
                },
            ))
            .into_element(),
    ]
}

// The field writes straight into its own state, so a keystroke lands where the Save reads.
fn field(title: Message, value: State<String>, multiline: bool) -> Element {
    let palette = use_palette();

    rect()
        .width(Size::fill())
        .spacing(space::SM)
        .child(label().body().color(palette.muted).text(text(title)))
        .child(
            Input::new(value)
                // The field draws the one hairline, and the accent on focus, so nothing wraps it.
                .theme_layout(InputLayoutThemePartial {
                    corner_radius: Some(Preference::Specific(CornerRadius::new_all(radius::SM))),
                    padding: Some(Preference::Specific(Gaps::new_all(FIELD_PAD))),
                })
                .multiline(multiline)
                .width(Size::fill())
                .height(Size::px(match multiline {
                    true => FIELD_HEIGHT * 2.,
                    false => FIELD_HEIGHT,
                })),
        )
        .into_element()
}

// A quiet mark in the rail: the caller names its message, and the rail names its colour and size.
fn glyph(
    name: &'static str,
    bytes: Bytes,
    hint: Message,
    press: impl FnMut(Event<PressEventData>) + 'static,
) -> Element {
    let palette = use_palette();

    rect()
        .width(Size::px(SECTION_MARK))
        .height(Size::px(SECTION_MARK))
        .center()
        .corner_radius(radius::SM)
        .cursor(CursorIcon::Pointer)
        .a11y_alt(text(hint).into_owned())
        .child(
            SvgViewer::new((name, bytes))
                .color(palette.muted)
                .width(Size::px(SECTION_MARK))
                .height(Size::px(SECTION_MARK)),
        )
        .on_press(press)
        .into_element()
}
