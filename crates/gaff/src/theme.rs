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
// The wash a folder paints while a carried row would land inside it.
const ACCENT_SOFT: Color = Color::from_argb(26, 86, 120, 214);
const SCRIM: Color = Color::from_af32rgb(0.59, 0, 0, 0);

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

pub fn use_palette() -> PaletteTheme {
    get_theme!(None::<PaletteThemePartial>, PaletteThemePreference, "gaff")
}
