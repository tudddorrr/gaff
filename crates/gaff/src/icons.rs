// The app's marks, drawn from Tabler Icons (MIT, © Paweł Kuna and contributors). One set, on its
// own 24 grid, and the stroke and the joins stand once on the group they share.
use rune::Icon;

// Tabler draws at 2. This one is thinner, so a mark holds its weight beside a hairline.
macro_rules! mark {
    ($name:ident, $id:literal, $body:literal) => {
        pub static $name: Icon = Icon {
            name: $id,
            view: 24.0,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</g>"
            ),
        };
    };
}

mark!(
    FILE_PLUS,
    "gaff-file-plus",
    r#"<path d="M14 3v4a1 1 0 0 0 1 1h4"/><path d="M17 21h-10a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2h7l5 5v11a2 2 0 0 1 -2 2"/><path d="M12 11l0 6"/><path d="M9 14l6 0"/>"#
);
mark!(
    FOLDER_PLUS,
    "gaff-folder-plus",
    r#"<path d="M12 19h-7a2 2 0 0 1 -2 -2v-11a2 2 0 0 1 2 -2h4l3 3h7a2 2 0 0 1 2 2v3.5"/><path d="M16 19h6"/><path d="M19 16v6"/>"#
);
mark!(
    SETTINGS,
    "gaff-settings",
    r#"<path d="M10.325 4.317c.426 -1.756 2.924 -1.756 3.35 0a1.724 1.724 0 0 0 2.573 1.066c1.543 -.94 3.31 .826 2.37 2.37a1.724 1.724 0 0 0 1.065 2.572c1.756 .426 1.756 2.924 0 3.35a1.724 1.724 0 0 0 -1.066 2.573c.94 1.543 -.826 3.31 -2.37 2.37a1.724 1.724 0 0 0 -2.572 1.065c-.426 1.756 -2.924 1.756 -3.35 0a1.724 1.724 0 0 0 -2.573 -1.066c-1.543 .94 -3.31 -.826 -2.37 -2.37a1.724 1.724 0 0 0 -1.065 -2.572c-1.756 -.426 -1.756 -2.924 0 -3.35a1.724 1.724 0 0 0 1.066 -2.573c-.94 -1.543 .826 -3.31 2.37 -2.37c1 .608 2.296 .07 2.572 -1.065"/><path d="M9 12a3 3 0 1 0 6 0a3 3 0 0 0 -6 0"/>"#
);
mark!(
    CLOSE,
    "gaff-close",
    r#"<path d="M18 6l-12 12"/><path d="M6 6l12 12"/>"#
);
mark!(
    BACK,
    "gaff-back",
    r#"<path d="M5 12l14 0"/><path d="M5 12l6 6"/><path d="M5 12l6 -6"/>"#
);
mark!(
    ALERT,
    "gaff-alert",
    r#"<path d="M3 12a9 9 0 1 0 18 0a9 9 0 0 0 -18 0"/><path d="M12 8v4"/><path d="M12 16h.01"/>"#
);
mark!(
    AGENTS,
    "gaff-agents",
    r#"<path d="M16 18a2 2 0 0 1 2 2a2 2 0 0 1 2 -2a2 2 0 0 1 -2 -2a2 2 0 0 1 -2 2m0 -12a2 2 0 0 1 2 2a2 2 0 0 1 2 -2a2 2 0 0 1 -2 -2a2 2 0 0 1 -2 2m-7 12a6 6 0 0 1 6 -6a6 6 0 0 1 -6 -6a6 6 0 0 1 -6 6a6 6 0 0 1 6 6"/>"#
);
mark!(
    CONNECTORS,
    "gaff-connectors",
    r#"<path d="M4 7h3a1 1 0 0 0 1 -1v-1a2 2 0 0 1 4 0v1a1 1 0 0 0 1 1h3a1 1 0 0 1 1 1v3a1 1 0 0 0 1 1h1a2 2 0 0 1 0 4h-1a1 1 0 0 0 -1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-1a2 2 0 0 0 -4 0v1a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1h1a2 2 0 0 0 0 -4h-1a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1"/>"#
);
mark!(
    CHAT,
    "gaff-chat",
    r#"<path d="M3 20l1.3 -3.9c-2.324 -3.437 -1.426 -7.872 2.1 -10.374c3.526 -2.501 8.59 -2.296 11.845 .48c3.255 2.777 3.695 7.266 1.029 10.501c-2.666 3.235 -7.615 4.215 -11.574 2.293l-4.7 1"/>"#
);
mark!(
    SEARCH,
    "gaff-search",
    r#"<path d="M3 10a7 7 0 1 0 14 0a7 7 0 1 0 -14 0"/><path d="M21 21l-6 -6"/>"#
);
mark!(
    SEND,
    "gaff-send",
    r#"<path d="M10 14l11 -11"/><path d="M21 3l-6.5 18a.55 .55 0 0 1 -1 0l-3.5 -7l-7 -3.5a.55 .55 0 0 1 0 -1l18 -6.5"/>"#
);
mark!(
    FOLDER,
    "gaff-folder",
    r#"<path d="M5 4h4l3 3h7a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-11a2 2 0 0 1 2 -2"/>"#
);
mark!(
    FOLDER_OPEN,
    "gaff-folder-open",
    r#"<path d="M5 19l2.757 -7.351a1 1 0 0 1 .936 -.649h12.307a1 1 0 0 1 .986 1.164l-.996 5.211a2 2 0 0 1 -1.964 1.625h-14.026a2 2 0 0 1 -2 -2v-11a2 2 0 0 1 2 -2h4l3 3h7a2 2 0 0 1 2 2v2"/>"#
);
mark!(
    FILE_TEXT,
    "gaff-file-text",
    r#"<path d="M14 3v4a1 1 0 0 0 1 1h4"/><path d="M17 21h-10a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2h7l5 5v11a2 2 0 0 1 -2 2"/><path d="M9 9l1 0"/><path d="M9 13l6 0"/><path d="M9 17l6 0"/>"#
);
mark!(
    EYE,
    "gaff-eye",
    r#"<path d="M10 12a2 2 0 1 0 4 0a2 2 0 0 0 -4 0"/><path d="M21 12c-2.4 4 -5.4 6 -9 6c-3.6 0 -6.6 -2 -9 -6c2.4 -4 5.4 -6 9 -6c3.6 0 6.6 2 9 6"/>"#
);
mark!(
    EYE_OFF,
    "gaff-eye-off",
    r#"<path d="M10.585 10.587a2 2 0 0 0 2.829 2.828"/><path d="M16.681 16.673a8.717 8.717 0 0 1 -4.681 1.327c-3.6 0 -6.6 -2 -9 -6c1.272 -2.12 2.712 -3.678 4.32 -4.674m2.86 -1.146a9.055 9.055 0 0 1 1.82 -.18c3.6 0 6.6 2 9 6c-.666 1.11 -1.379 2.067 -2.138 2.87"/><path d="M3 3l18 18"/>"#
);

// The kit draws its own glyphs. The window draws one set, so the five it reaches for answer here.
pub fn from_kit(icon: &Icon) -> Option<&'static Icon> {
    match icon.name {
        "kit-folder" => Some(&FOLDER),
        "kit-folder-open" => Some(&FOLDER_OPEN),
        "kit-file-text" => Some(&FILE_TEXT),
        "kit-eye" => Some(&EYE),
        "kit-eye-off" => Some(&EYE_OFF),
        _ => None,
    }
}

// A mark on a link that leaves the app, so a press is known to open a browser.
mark!(
    EXTERNAL,
    "gaff-external",
    r#"<path d="M12 6h-6a2 2 0 0 0 -2 2v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2 -2v-6"/><path d="M11 13l9 -9"/><path d="M15 4h5v5"/>"#
);
mark!(
    PENCIL,
    "gaff-pencil",
    r#"<path d="M7 7h-1a2 2 0 0 0 -2 2v9a2 2 0 0 0 2 2h9a2 2 0 0 0 2 -2v-1"/><path d="M20.385 6.585a2.1 2.1 0 0 0 -2.97 -2.97l-8.415 8.385v3h3l8.385 -8.415z"/><path d="M16 5l3 3"/>"#
);
mark!(
    TRASH,
    "gaff-trash",
    r#"<path d="M4 7l16 0"/><path d="M10 11l0 6"/><path d="M14 11l0 6"/><path d="M5 7l1 12a2 2 0 0 0 2 2h8a2 2 0 0 0 2 -2l1 -12"/><path d="M9 7v-3a1 1 0 0 1 1 -1h4a1 1 0 0 1 1 1v3"/>"#
);

// A brand mark is its own filled shape, so it takes no stroke from the group.
//
// OpenCode's square with a square hole, on this set's 24 grid. Its favicon draws the same shape
// at 512, a ring 96 in from every edge.
pub static OPENCODE: Icon = Icon {
    name: "gaff-opencode",
    view: 24.0,
    body: r#"<path fill="currentColor" fill-rule="evenodd" d="M22 24H2V0h20zM17 4.8H7v14.4h10z"/>"#,
};

pub static TRELLO: Icon = Icon {
    name: "gaff-trello",
    view: 24.0,
    body: r#"<path fill="currentColor" d="M21.147 0H2.853A2.86 2.86 0 000 2.853v18.294A2.86 2.86 0 002.853 24h18.294A2.86 2.86 0 0024 21.147V2.853A2.86 2.86 0 0021.147 0zM10.34 17.287a.953.953 0 01-.953.953h-4a.954.954 0 01-.954-.953V5.38a.953.953 0 01.954-.953h4a.954.954 0 01.953.953zm9.233-5.467a.944.944 0 01-.953.947h-4a.947.947 0 01-.953-.947V5.38a.953.953 0 01.953-.953h4a.954.954 0 01.953.953z"/>"#,
};

/// The mark of a service, by the id the server gives it.
pub fn service(source: &str) -> &'static Icon {
    match source {
        "trello" => &TRELLO,
        _ => &CONNECTORS,
    }
}

/// The mark of the subscription an agent is added under, by the id the server gives it.
pub fn provider(id: &str) -> &'static Icon {
    match id {
        "opencode-go" => &OPENCODE,
        _ => &AGENTS,
    }
}
