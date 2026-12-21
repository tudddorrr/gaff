#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gaff::screen::Screen;
use gaff::ui::Start;

mod fixtures;
mod keys;
mod server;
mod waits;
mod window;

pub use fixtures::*;
pub use keys::*;
pub use server::*;
pub use waits::*;
pub use window::*;

pub const SIZE: (f32, f32) = (1280., 720.);
// The empty room under and beside the document where a press clears the selection.
pub const EMPTY_ROOM: (f64, f64) = (700., 600.);
// Mirrors `theme::ROW_HEIGHT`, so a drag can aim at a band from a label's centre.
pub const ROW_HEIGHT: f64 = gaff::theme::ROW_HEIGHT as f64;
pub const SERVER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server");
pub const STEP: Duration = Duration::from_millis(20);
pub const PATIENCE: Duration = Duration::from_secs(15);
pub const READY: Duration = Duration::from_secs(20);

/// A data directory of the flow's own, cleared of the view the last run saved.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gaff-{name}-{}", std::process::id()));

    fs::create_dir_all(&dir).unwrap();
    let _ = fs::remove_file(dir.join("state.json"));

    dir
}

/// Where the window finds a server and a person, or leaves them to the local device.
pub fn begin(server: Option<&str>, user: Option<&str>, data_dir: &Path) -> Start {
    Start {
        server: server.map(str::to_string),
        user: user.map(|raw| raw.parse().expect("a user id")),
        data_dir: data_dir.to_path_buf(),
    }
}

/// The committed blocks as markdown, mirroring the server's toMarkdown for flow assertions.
pub fn markdown(screen: &Screen) -> String {
    let blocks = screen.committed();
    let mut out = String::new();
    let mut numbered = 0usize;

    for (index, block) in blocks.iter().enumerate() {
        numbered = match block.kind == "numbered" {
            true => numbered + 1,
            false => 0,
        };

        if index > 0 {
            let list = |kind: &str| kind == "bullet" || kind == "numbered";

            out.push_str(match list(&block.kind) && list(&blocks[index - 1].kind) {
                true => "\n",
                false => "\n\n",
            });
        }

        let lines: Vec<&str> = block.text.split('\n').collect();

        match block.kind.as_str() {
            "heading1" => out.push_str(&format!("# {}", block.text)),
            "heading2" => out.push_str(&format!("## {}", block.text)),
            "heading3" => out.push_str(&format!("### {}", block.text)),
            "heading4" => out.push_str(&format!("#### {}", block.text)),
            "heading5" => out.push_str(&format!("##### {}", block.text)),
            "heading6" => out.push_str(&format!("###### {}", block.text)),
            "bullet" => {
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }

                    match i {
                        0 => out.push_str(&format!("- {line}")),
                        _ => out.push_str(line),
                    }
                }
            }
            "numbered" => {
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }

                    match i {
                        0 => out.push_str(&format!("{numbered}. {line}")),
                        _ => out.push_str(line),
                    }
                }
            }
            "quote" => {
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }

                    match line.is_empty() {
                        true => out.push('>'),
                        false => out.push_str(&format!("> {line}")),
                    }
                }
            }
            "code" => {
                if block.text.is_empty() {
                    out.push_str("```\n```");
                } else {
                    out.push_str(&format!("```\n{}\n```", block.text));
                }
            }
            "image" => out.push_str(&format!(
                "![{}]({})",
                block.alt.as_deref().unwrap_or(""),
                block.text
            )),
            _ => out.push_str(&block.text),
        }
    }

    out
}
