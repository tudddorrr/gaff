use rune::Icon;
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

// The air between two rows.
pub const ROW_GAP: f32 = 4.;

// The window's own bar, across the top: a tab or the search sits in it, 8 above and 8 below.
pub const TOPBAR: f32 = 44.;

// A readable column of text. The document and the settings form each take one.
pub const DOC: f32 = 680.;

// A tab's name stops here, so three open documents never squeeze the bar; the rest elides.
pub const TAB: f32 = 160.;

// The search palette: a field over a list, floating 120 below the window's top edge.
pub const PALETTE: f32 = 560.;
pub const PALETTE_TOP: f32 = 120.;
pub const PALETTE_INPUT: f32 = 48.;

// How many documents the palette lists before it stops.
pub const HITS: usize = 8;

// One level of the tree steps in by this much. The kit's sidebar row steps in by its own, and a
// depth of zero is what the deepest test walks, so the number here names a level, not a width.
pub const INDENT: f32 = 16.;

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

// The edge a drag finds and the eye does not.
pub const GRIP: f32 = 6.;

// A drag past this leaves the pane too little, so a panel stops here however far it travels.
pub const PANEL_MAX: f32 = 640.;

// The settings form, and the card a delete confirm draws: a column wide enough for a sentence.
pub const FORM: f32 = 480.;
pub const DIALOG: f32 = 320.;

// The colour tokens and the type come from Rune, so a view names one and never a value.
pub fn kit(dark: bool) -> Kit {
    let mut kit = Kit::neutral(dark);

    // A ring around the whole pane would shout over the caret, which is what says where typing
    // goes, so the window's ring is a hairline of the accent rather than the accent itself.
    kit.c.border_focus = kit.c.border_focus.alpha(0.35);

    kit
}

pub mod icon {
    use super::Icon;

    // A page with its corner cut and a plus in its middle: one shape fewer than a page and a
    // floating plus, which muddled at 16 points.
    pub static FILE_PLUS: Icon = Icon {
        name: "gaff-file-plus",
        view: 16.0,
        body: r#"<path d="M3.5 1.5H9L12.5 5V14.5H3.5V1.5Z" stroke="currentColor" stroke-linejoin="round"/><path d="M9 1.5V5H12.5" stroke="currentColor" stroke-linejoin="round"/><path d="M8 7.5V11.5M6 9.5H10" stroke="currentColor" stroke-linecap="round"/>"#,
    };
    pub static FOLDER_PLUS: Icon = Icon {
        name: "gaff-folder-plus",
        view: 16.0,
        body: r#"<path d="M1.5 12.5V3.5H6L7.5 5.5H13V12.5Z" stroke="currentColor" stroke-linejoin="round"/><path d="M7.25 7.5V10.5M5.75 9H8.75" stroke="currentColor" stroke-linecap="round"/>"#,
    };
    // Lucide's `settings` (ISC, © Cole Bemis and Lucide contributors): the standard gear, drawn
    // once by someone who checked it rather than teeth placed by hand at 16 points.
    pub static SETTINGS: Icon = Icon {
        name: "gaff-settings",
        view: 24.0,
        body: r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" stroke="currentColor" stroke-linejoin="round"/><circle cx="12" cy="12" r="3" stroke="currentColor"/>"#,
    };
    pub static CLOSE: Icon = Icon {
        name: "gaff-close",
        view: 16.0,
        body: r#"<path d="M4 4L12 12M12 4L4 12" stroke="currentColor" stroke-linecap="round"/>"#,
    };
    // A left arrow reads as "back" where a chevron reads as "fold this open".
    pub static BACK: Icon = Icon {
        name: "gaff-back",
        view: 16.0,
        body: r#"<path d="M13.5 8H2.5M7 3.5L2.5 8L7 12.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    // A failure's mark: a ring with a bang in it, which reads before the words do.
    pub static ALERT: Icon = Icon {
        name: "gaff-alert",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor"/><path d="M8 4.75V8.75" stroke="currentColor" stroke-linecap="round"/><circle cx="8" cy="11" r="0.85" fill="currentColor"/>"#,
    };
    // The agent page's mark: a head, two eyes and an antenna.
    pub static AGENTS: Icon = Icon {
        name: "gaff-agents",
        view: 16.0,
        body: r#"<path d="M3 6.5H13V13H3V6.5Z" stroke="currentColor" stroke-linejoin="round"/><path d="M8 6.5V3.5M6.5 3.5H9.5" stroke="currentColor" stroke-linecap="round"/><circle cx="5.75" cy="9.5" r="0.9" fill="currentColor"/><circle cx="10.25" cy="9.5" r="0.9" fill="currentColor"/><path d="M1.5 9V11M14.5 9V11" stroke="currentColor" stroke-linecap="round"/>"#,
    };
    // A page with a tail: the chat, as a mark.
    pub static CHAT: Icon = Icon {
        name: "gaff-chat",
        view: 16.0,
        body: r#"<path d="M2.5 3.5H13.5V10.5H7.5L4.5 13V10.5H2.5V3.5Z" stroke="currentColor" stroke-linejoin="round"/>"#,
    };
    pub static SEARCH: Icon = Icon {
        name: "gaff-search",
        view: 16.0,
        body: r#"<path d="M14 14L10.35 10.35" stroke="currentColor" stroke-linecap="round"/><circle cx="6.9" cy="6.9" r="4.9" stroke="currentColor"/>"#,
    };
    pub static SEND: Icon = Icon {
        name: "gaff-send",
        view: 16.0,
        body: r#"<path d="M2 8L14 2.5L8.5 14L7 9Z" stroke="currentColor" stroke-linejoin="round"/>"#,
    };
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

        for (name, ink, under) in [
            ("a row", k.c.text_base, k.c.layer_01),
            ("a caption", k.c.text_faint, k.c.layer_01),
            ("the pane", k.c.text_base, k.c.page),
        ] {
            let ratio = contrast(ink, under);

            assert!(ratio >= 4.5, "{name} reads {ratio:.2}:1");
        }
    }
}
