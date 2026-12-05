use std::env;
use std::path::PathBuf;

use crate::discovery;
use freya::prelude::*;

const BG: (u8, u8, u8) = (24, 24, 24);
const FG: (u8, u8, u8) = (228, 228, 231);
const MUTED: (u8, u8, u8) = (128, 128, 136);
const DEV_HINT: &str = "dev build: pnpm -C server dev";

#[derive(Clone)]
pub struct Start {
    pub server: Option<String>,
    pub data_dir: PathBuf,
}

pub fn start_from_env() -> Start {
    Start {
        server: env::var("GAFF_SERVER")
            .ok()
            .filter(|url| !url.trim().is_empty()),
        data_dir: discovery::data_dir(),
    }
}

#[derive(Clone)]
pub struct Status {
    headline: String,
    detail: &'static str,
    color: (u8, u8, u8),
    connected: bool,
}

pub fn status(start: &Start) -> Status {
    match discovery::resolve(start.server.clone(), &start.data_dir) {
        Some(server) if server.reachable => Status {
            headline: server.http,
            detail: "connected",
            color: FG,
            connected: true,
        },
        Some(server) => Status {
            headline: server.http,
            detail: "not responding",
            color: MUTED,
            connected: false,
        },
        None => Status {
            headline: "not connected".into(),
            detail: "no gaff server on this computer",
            color: MUTED,
            connected: false,
        },
    }
}

pub fn app(start: Start) -> impl IntoElement {
    let status = use_hook(move || status(&start));
    let mut children = vec![
        label().font_size(32.).text("gaff").into_element(),
        label()
            .font_size(15.)
            .color(status.color)
            .text(status.headline)
            .into_element(),
        label()
            .font_size(12.)
            .color(MUTED)
            .text(status.detail)
            .into_element(),
    ];

    if cfg!(debug_assertions) && !status.connected {
        children.push(
            label()
                .font_size(11.)
                .color(MUTED)
                .text(DEV_HINT)
                .into_element(),
        );
    }

    rect()
        .expanded()
        .center()
        .spacing(6.)
        .background(BG)
        .color(FG)
        .children(children)
}
