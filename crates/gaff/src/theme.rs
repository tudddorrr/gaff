use freya::prelude::*;

// Freya fixes the 26 ColorsSheet slots, so a colour with no slot lives under a key of ours.
define_theme! {
    %[no_ext]
    pub Palette {
        %[fields]
        raised: Color,
        hairline: Color,
        guide: Color,
        marker: Color,
        selected: Color,
        accent: Color,
        accent_soft: Color,
        muted: Color,
        scrim: Color,
        danger: Color,
    }
}

const CANVAS: Color = Color::from_rgb(24, 24, 24);
const RAISED: Color = Color::from_rgb(31, 31, 34);
const SELECTED: Color = Color::from_rgb(45, 45, 52);
const HAIRLINE: Color = Color::from_rgb(43, 43, 48);
// Lighter than the panel and the selected row, so a guide shows over both.
const GUIDE: Color = Color::from_rgb(58, 58, 66);
const TEXT: Color = Color::from_rgb(228, 228, 231);
const MUTED: Color = Color::from_rgb(128, 128, 136);
const ACCENT: Color = Color::from_rgb(86, 120, 214);
// The only fill that carries white text, so it goes one step darker than the accent.
const ACCENT_FILL: Color = Color::from_rgb(78, 110, 204);
// The wash a folder paints while a carried row would land inside it.
const ACCENT_SOFT: Color = Color::from_argb(26, 86, 120, 214);
const SCRIM: Color = Color::from_af32rgb(0.59, 0, 0, 0);
// A red that reads on the raised menu, so the one action with no undo stands apart.
const DANGER: Color = Color::from_rgb(226, 108, 108);

pub mod space {
    pub const XXS: f32 = 2.;
    pub const XS: f32 = 4.;
    pub const SM: f32 = 8.;
    pub const MD: f32 = 12.;
    pub const LG: f32 = 16.;
    pub const XL: f32 = 20.;
}

pub mod radius {
    pub const SM: f32 = 4.;
    pub const MD: f32 = 8.;
}

// Type keeps its own scale, xs to 4xl, so these sizes sit off the 4 grid that spacing keeps.
pub mod font {
    pub const XS: f32 = 12.;
    pub const SM: f32 = 14.;
    pub const MD: f32 = 16.;
    pub const LG: f32 = 18.;
    pub const XL: f32 = 20.;
    pub const XXL: f32 = 24.;
    pub const XXXL: f32 = 30.;
    pub const XXXXL: f32 = 36.;
}

// A hairline and the drop marker are ink, not rhythm, so they stay off the 4 grid.
pub mod stroke {
    pub const HAIRLINE: f32 = 1.;
    pub const MARKER: f32 = 2.;
}

// A row is held together by its glyph, so it does not come from the spacing scale.
pub const ROW_HEIGHT: f32 = 32.;

// The width the tree starts at. A flow reads the tree through it, so a pane title is never a row.
pub const SIDEBAR: f32 = 240.;

// A panel narrower than this stops holding the words, so a drag on its edge stops there.
pub const SIDEBAR_FLOOR: f32 = 160.;

// The width the chat starts at. Both panels take a drag from there.
pub const CHAT: f32 = 320.;
pub const CHAT_FLOOR: f32 = 240.;

// The strip at the top of a pane. The sidebar's header and the pane's bar share it, so a mark,
// a title and the switcher stand on one line.
pub const BAR_HEIGHT: f32 = 32.;

// One level of the tree steps in by this much, so a nested mark takes its place under the name above it.
pub const INDENT: f32 = space::XL;

pub fn gaff_theme() -> Theme {
    let mut theme = dark_theme();

    // `dark_theme` lifts its accent from the operating system, so ours goes on after it.
    let colors = &mut theme.colors;

    colors.primary = ACCENT;
    colors.secondary = ACCENT;
    colors.tertiary = ACCENT;
    colors.background = CANVAS;
    colors.surface_primary = HAIRLINE;
    colors.surface_secondary = SELECTED;
    colors.surface_tertiary = RAISED;
    colors.surface_inverse = MUTED;
    colors.surface_inverse_secondary = TEXT;
    colors.surface_inverse_tertiary = TEXT;
    colors.border = HAIRLINE;
    colors.border_focus = ACCENT;
    colors.border_disabled = HAIRLINE;
    colors.text_primary = TEXT;
    colors.text_secondary = TEXT;
    colors.text_placeholder = MUTED;
    colors.text_highlight = ACCENT;
    colors.focus = ACCENT;
    colors.active = SELECTED;
    colors.disabled = MUTED;
    colors.overlay = SCRIM;

    theme.set(
        "gaff",
        PaletteThemePreference {
            raised: Preference::Reference("surface_tertiary"),
            hairline: Preference::Reference("border"),
            guide: Preference::Specific(GUIDE),
            marker: Preference::Reference("primary"),
            selected: Preference::Reference("surface_secondary"),
            accent: Preference::Reference("primary"),
            accent_soft: Preference::Specific(ACCENT_SOFT),
            muted: Preference::Reference("text_placeholder"),
            scrim: Preference::Reference("overlay"),
            danger: Preference::Specific(DANGER),
        },
    );

    theme.set(
        "input",
        InputColorsThemePreference {
            background: Preference::Specific(Color::TRANSPARENT),
            focus_background: Preference::Specific(Color::TRANSPARENT),
            border_fill: Preference::Reference("border"),
            focus_border_fill: Preference::Reference("primary"),
            color: Preference::Reference("text_primary"),
            placeholder_color: Preference::Reference("text_placeholder"),
        },
    );
    theme.set(
        "flat_input",
        InputColorsThemePreference {
            background: Preference::Specific(Color::TRANSPARENT),
            focus_background: Preference::Specific(Color::TRANSPARENT),
            border_fill: Preference::Specific(Color::TRANSPARENT),
            focus_border_fill: Preference::Specific(Color::TRANSPARENT),
            color: Preference::Reference("text_primary"),
            placeholder_color: Preference::Reference("text_placeholder"),
        },
    );
    // An inline field sits on a row, so it takes no room of its own.
    theme.set(
        "input_layout",
        InputLayoutThemePreference {
            corner_radius: Preference::Specific(CornerRadius::new_all(radius::SM)),
            padding: Preference::Specific(Gaps::new(0., space::XS, 0., space::XS)),
        },
    );
    theme.set(
        "expanded_input_layout",
        InputLayoutThemePreference {
            corner_radius: Preference::Specific(CornerRadius::new_all(0.)),
            padding: Preference::Specific(Gaps::new_all(space::LG)),
        },
    );

    // A button takes the window's own radius, so no corner is rounder than a row's.
    theme.set(
        "button_layout",
        ButtonLayoutThemePreference {
            // A word takes more room beside it than above it, so the button sits wide and low.
            padding: Preference::Specific(Gaps::new(space::SM, space::LG, space::SM, space::LG)),
            margin: Preference::Specific(Gaps::new_all(0.)),
            corner_radius: Preference::Specific(CornerRadius::new_all(radius::SM)),
            width: Preference::Specific(Size::Inner),
            height: Preference::Specific(Size::Inner),
        },
    );
    // A filled button puts its word on the accent, so the fill goes a step darker than the mark.
    theme.set(
        "filled_button",
        ButtonColorsThemePreference {
            background: Preference::Specific(ACCENT_FILL),
            hover_background: Preference::Specific(ACCENT_FILL * 0.9),
            border_fill: Preference::Specific(Color::TRANSPARENT),
            focus_border_fill: Preference::Reference("secondary"),
            color: Preference::Specific(Color::WHITE),
        },
    );
    // A divider the pointer finds and the eye does not, so both panels keep their own edge.
    theme.set(
        "resizable_handle",
        ResizableHandleThemePreference {
            background: Preference::Specific(Color::TRANSPARENT),
            hover_background: Preference::Reference("primary"),
            corner_radius: Preference::Specific(CornerRadius::new_all(radius::SM)),
        },
    );
    // A menu row takes a small radius, so a hover reads as a row and not as a pill, and keeps a margin from the edge.
    theme.set(
        "menu_item",
        MenuItemThemePreference {
            background: Preference::Specific(Color::TRANSPARENT),
            hover_background: Preference::Reference("surface_secondary"),
            select_background: Preference::Reference("surface_primary"),
            border_fill: Preference::Specific(Color::TRANSPARENT),
            focus_border_fill: Preference::Reference("border_focus"),
            corner_radius: Preference::Specific(CornerRadius::new_all(radius::SM)),
            color: Preference::Reference("text_primary"),
            select_color: Preference::Reference("text_primary"),
        },
    );
    theme.set(
        "menu_container",
        MenuContainerThemePreference {
            background: Preference::Reference("background"),
            padding: Preference::Specific(Gaps::new_all(space::SM)),
            shadow: Preference::Reference("shadow"),
            border_fill: Preference::Reference("surface_primary"),
            corner_radius: Preference::Specific(CornerRadius::new_all(radius::MD)),
        },
    );

    theme.set(
        "typography",
        TypographyThemePreference {
            title: Preference::Specific(font::XL),
            subtitle: Preference::Specific(font::LG),
            body: Preference::Specific(font::SM),
            caption: Preference::Specific(font::XS),
            overline: Preference::Specific(font::XS),
        },
    );
    theme.set(
        "markdown_viewer",
        MarkdownViewerThemePreference {
            color: Preference::Reference("text_primary"),
            color_link: Preference::Reference("text_highlight"),
            background_code: Preference::Reference("surface_tertiary"),
            color_code: Preference::Reference("text_primary"),
            background_blockquote: Preference::Reference("surface_tertiary"),
            border_blockquote: Preference::Reference("surface_primary"),
            background_divider: Preference::Reference("border"),
            // Six heading levels step down one token at a time, so the order never inverts.
            heading_h1: Preference::Specific(font::XXXXL),
            heading_h2: Preference::Specific(font::XXXL),
            heading_h3: Preference::Specific(font::XXL),
            heading_h4: Preference::Specific(font::XL),
            heading_h5: Preference::Specific(font::LG),
            heading_h6: Preference::Specific(font::MD),
            paragraph_size: Preference::Specific(font::MD),
            code_font_size: Preference::Specific(font::MD),
            table_font_size: Preference::Specific(font::MD),
        },
    );

    theme
}

/// The size the theme gives body text, which a field shows so its words match the row they edit.
pub fn body_size() -> f32 {
    get_theme!(
        None::<TypographyThemePartial>,
        TypographyThemePreference,
        "typography"
    )
    .body
}

pub fn use_palette() -> PaletteTheme {
    get_theme!(None::<PaletteThemePartial>, PaletteThemePreference, "gaff")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    // WCAG relative luminance, which a contrast ratio divides.
    fn luminance(color: Color) -> f32 {
        let channel = |c: u8| {
            let c = f32::from(c) / 255.;

            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };

        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (lighter, darker) = if luminance(a) > luminance(b) {
            (a, b)
        } else {
            (b, a)
        };

        (luminance(lighter) + 0.05) / (luminance(darker) + 0.05)
    }

    #[test]
    fn the_filled_button_word_clears_aa() {
        let rest = contrast(Color::WHITE, ACCENT_FILL);
        let hover = contrast(Color::WHITE, ACCENT_FILL * 0.9);

        assert!(rest >= 4.5, "white on the filled button reads {rest:.2}:1");
        assert!(
            hover >= 4.5,
            "white on the filled button hovered reads {hover:.2}:1"
        );
    }

    // Every colour token, under the name DESIGN.md gives it.
    const COLORS: &[(&str, Color)] = &[
        ("canvas", CANVAS),
        ("raised", RAISED),
        ("selected", SELECTED),
        ("hairline", HAIRLINE),
        ("guide", GUIDE),
        ("text", TEXT),
        ("muted", MUTED),
        ("primary", ACCENT),
        ("primary-fill", ACCENT_FILL),
        ("primary-wash", ACCENT_SOFT),
        ("on-primary", Color::WHITE),
        ("scrim", SCRIM),
        ("danger", DANGER),
    ];

    const TYPE: &[(&str, f32)] = &[
        ("xs", font::XS),
        ("sm", font::SM),
        ("md", font::MD),
        ("lg", font::LG),
        ("xl", font::XL),
        ("2xl", font::XXL),
        ("3xl", font::XXXL),
        ("4xl", font::XXXXL),
    ];

    const SPACING: &[(&str, f32)] = &[
        ("xxs", space::XXS),
        ("xs", space::XS),
        ("sm", space::SM),
        ("md", space::MD),
        ("lg", space::LG),
        ("xl", space::XL),
        ("indent", INDENT),
        ("row", ROW_HEIGHT),
        ("bar", BAR_HEIGHT),
        ("sidebar", SIDEBAR),
        ("sidebar-floor", SIDEBAR_FLOOR),
        ("chat", CHAT),
        ("chat-floor", CHAT_FLOOR),
    ];

    const RADIUS: &[(&str, f32)] = &[("sm", radius::SM), ("md", radius::MD)];

    fn design_md() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DESIGN.md");

        fs::read_to_string(&path).expect("DESIGN.md sits at the root")
    }

    fn hex(color: Color) -> String {
        let (r, g, b, a) = (color.r(), color.g(), color.b(), color.a());

        if a == u8::MAX {
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
        }
    }

    #[test]
    fn design_md_names_what_the_theme_holds() {
        let doc = design_md();

        for (name, color) in COLORS {
            let line = format!("  {name}: '{}'", hex(*color));

            assert!(doc.contains(&line), "DESIGN.md has no line `{line}`");
        }

        for (name, size) in TYPE {
            let block = format!("  {name}:\n    fontFamily: System UI\n    fontSize: {size}px");

            assert!(doc.contains(&block), "DESIGN.md has no `{block}`");
        }

        for (name, length) in SPACING.iter().chain(RADIUS) {
            let line = format!("  {name}: {length}px");

            assert!(doc.contains(&line), "DESIGN.md has no line `{line}`");
        }
    }
}
