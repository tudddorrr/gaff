use rune_kit::Kit;

pub mod space {
    pub const XXS: f32 = 2.;
    pub const XS: f32 = 4.;
    pub const SM: f32 = 8.;
    pub const MD: f32 = 12.;
    pub const LG: f32 = 16.;
    pub const XL: f32 = 20.;
    pub const XXL: f32 = 24.;
    pub const XXXL: f32 = 32.;
    pub const XXXXL: f32 = 48.;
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

// A row is held together by its glyph, so it does not come from the spacing scale. The row is
// shorter than the step between rows, so the list has air without the hit area growing.
pub const ROW_HEIGHT: f32 = 28.;

pub const ROW_GAP: f32 = 4.;

pub const TOPBAR: f32 = 44.;

pub const DOC: f32 = 720.;

// The narrowest the floating agent bar goes, beside its half-pane minimum.
pub const BAR_MIN: f32 = 280.;

// Extra air under the document's last block, so it can scroll clear of the floating agent bar.
pub const OVERSCROLL: f32 = 160.;

// The document's title box, drawn at the largest heading's size.
pub const TITLE: f32 = 48.;

// The air each block kind carries above and below itself, so blocks stand apart the way a page's
// blocks do instead of running line to line.
pub mod block {
    pub const TEXT_BEFORE: f32 = 4.;
    pub const TEXT_AFTER: f32 = 4.;
    pub const HEADING_BEFORE: f32 = 24.;
    pub const HEADING_AFTER: f32 = 8.;
    pub const LIST_BEFORE: f32 = 2.;
    pub const LIST_AFTER: f32 = 2.;
    pub const EMBED_BEFORE: f32 = 12.;
    pub const EMBED_AFTER: f32 = 12.;
    // The box an image or a video takes until it has a size of its own.
    pub const EMBED_HEIGHT: f32 = 160.;
}

// A photo block's bounds: the text column it fits, the tallest it stands at rest, and the
// narrowest a drag leaves it.
pub mod photo {
    pub const COLUMN: f32 = super::DOC - super::space::XXXL * 2.0;
    pub const MAX_HEIGHT: f32 = 480.;
    pub const MIN_WIDTH: f32 = 0.25;
}

// The line a document's text takes as a share of its size. A field has one line height for every
// line, so this sets the air inside a heading as well as between two lines of body text.
pub const LINE: f32 = 1.75;

pub const TAB: f32 = 160.;

pub const PALETTE: f32 = 560.;
pub const PALETTE_TOP: f32 = 120.;
pub const PALETTE_INPUT: f32 = 48.;

// The floating find bar over a document, its row and its match readout.
pub const FIND: f32 = 400.;
pub const FIND_ROW: f32 = 44.;
pub const FIND_COUNT: f32 = 80.;

// How many documents the palette lists before it stops.
pub const HITS: usize = 8;

// A palette row whose document matched in its body holds the matched line under the name.
pub const SEARCH_ROW: f32 = 44.;

// One level of the tree steps in by this much. The kit's sidebar row steps in by its own, and a
// depth of zero is what the deepest test walks, so the number here names a level, not a width.
pub const INDENT: f32 = 16.;

// The width the tree starts at. A flow reads the tree through it, so a pane title is never a row.
pub const SIDEBAR: f32 = 240.;

// The width the chat starts at. Both panels take a drag from there.
pub const CHAT: f32 = 320.;

// The narrowest either side panel goes: one floor, so the tree and the chat are held to the same
// width when a drag takes them down.
pub const PANEL_FLOOR: f32 = 240.;

// The strip across the document's top edge, where the other people in the room stand.
pub const BAR_HEIGHT: f32 = 32.;

// The edge a drag finds and the eye does not.
pub const GRIP: f32 = 6.;

// A drag past this leaves the pane too little, so a panel stops here however far it travels.
pub const PANEL_MAX: f32 = 640.;

// The column an agent's name holds in its row, so every model starts on the same line.
pub const AGENT: f32 = 104.;

// The settings page's column, wide enough for a sentence in a field.
pub const FORM: f32 = 480.;

// The delete confirm card and the link prompt over the document.
pub const DIALOG: f32 = 320.;

// A dialog that holds fields: wide enough for a key and the label over it.
pub const FORM_DIALOG: f32 = 400.;

// The menu a button opens: wide enough for a service's name beside its mark.
pub const MENU: f32 = 200.;

// The code language list a code block opens: wide enough for its search field and the longest name.
pub const CODE_LANGUAGE_MENU: f32 = 240.;

// The height the code language list shows before it scrolls: eight rows and the air between them.
pub const CODE_LANGUAGE_LIST: f32 = 8.0 * ROW_HEIGHT + 7.0 * ROW_GAP;

// The colour tokens and the type come from Rune, so a view names one and never a value.
pub fn kit(dark: bool) -> Kit {
    let mut kit = Kit::neutral(dark);

    // A ring around the whole pane would shout over the caret, which is what says where typing
    // goes, so the window's ring is a hairline of the accent rather than the accent itself.
    kit.c.border_focus = kit.c.border_focus.alpha(0.35);

    // The kit's prominent button is its contrast one, white on the neutral palette. The window has
    // one accent, and it is the colour of the button that submits, so the kit is told so.
    kit.c.bg_icon_button_contrast = kit.c.bg_accent;

    kit
}

pub fn body_style(k: &Kit) -> rune::TextStyle {
    rune::TextStyle {
        size: font::SM,
        line_height: font::SM * LINE,
        ..k.ty.ui
    }
}

// The kit the document's own fields read: body text at 14 on a 24.5 line with no field padding,
// since the document's column sets its own air. The rest of the app's text areas keep the kit's
// control size and padding.
pub fn doc_kit() -> Kit {
    let mut kit = kit(true);
    let style = body_style(&kit);

    kit.metrics.text_area = Some(rune_kit::TextAreaMetrics {
        style,
        padding: 0.0,
    });

    kit
}

#[cfg(test)]
mod tests {
    use super::*;

    // WCAG contrast: the lighter luminance over the darker, both plus the 0.05 floor.
    fn contrast(a: rune::Color, b: rune::Color) -> f32 {
        let (lighter, darker) = if a.luminance() > b.luminance() {
            (a, b)
        } else {
            (b, a)
        };

        (lighter.luminance() + 0.05) / (darker.luminance() + 0.05)
    }

    // The accent carries words on the send button, so it must hold them.
    #[test]
    fn a_word_on_the_accent_clears_aa() {
        let k = kit(true);

        assert!(
            contrast(k.c.submit_fg, k.c.bg_accent) >= 4.5,
            "the accent is thin under its words"
        );
    }

    // The words a person reads must clear the panel they sit on.
    #[test]
    fn the_tree_and_the_pane_read() {
        let k = kit(true);
        let pressed = rune_kit::over(k.c.pressed, k.c.page);

        for (name, ink, under) in [
            ("a row", k.c.text_base, k.c.page),
            ("a row in force", k.c.text_base, pressed),
            ("a chat line", k.c.text_base, k.c.bg_base),
            ("a caption", k.c.text_faint, k.c.page),
            ("a caption on the card", k.c.text_faint, k.c.bg_base),
            ("a caption in force", k.c.text_faint, pressed),
        ] {
            let ratio = contrast(rune_kit::over(ink, under), under);

            assert!(ratio >= 4.5, "{name} reads {ratio:.2}:1");
        }
    }
}
