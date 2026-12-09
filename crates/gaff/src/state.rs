use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ids::{DocumentId, FolderId};
use crate::tree::Row;

pub const FILE: &str = "state.json";

// A missing field reads as empty, so a file written by an older build still opens the window.
#[derive(Default, Serialize, Deserialize)]
pub struct View {
    #[serde(default)]
    pub document: Option<DocumentId>,
    #[serde(default)]
    pub expanded: Vec<FolderId>,
    #[serde(default)]
    pub selected: Option<Row>,
    // The view the window opens on. The preview, unless a person chose the editor.
    #[serde(default)]
    pub opens_in_editor: bool,
}

pub fn load(dir: &Path) -> View {
    let Ok(text) = fs::read_to_string(dir.join(FILE)) else {
        return View::default();
    };

    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save(dir: &Path, view: &View) {
    let Ok(text) = serde_json::to_string(view) else {
        return;
    };

    let _ = fs::write(dir.join(FILE), text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("gaff-state-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch dir");

        dir
    }

    #[test]
    fn a_view_comes_back_as_it_was_saved() {
        let dir = scratch("round-trip");
        let view = View {
            document: Some("0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11".parse().unwrap()),
            expanded: vec!["6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b".parse().unwrap()],
            selected: Some(Row::Folder(
                "6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b".parse().unwrap(),
            )),
            opens_in_editor: true,
        };

        save(&dir, &view);

        let back = load(&dir);
        let same = back.document == view.document
            && back.expanded == view.expanded
            && back.selected == view.selected
            && back.opens_in_editor == view.opens_in_editor;

        assert!(same, "the saved view came back changed");
    }

    #[test]
    fn a_file_from_an_older_build_still_opens_the_document() {
        let dir = scratch("older");

        fs::write(
            dir.join(FILE),
            r#"{"document":"0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11"}"#,
        )
        .expect("a state file");

        let back = load(&dir);

        assert_eq!(
            back.document,
            Some("0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11".parse().unwrap())
        );
        assert!(back.expanded.is_empty());
        assert!(back.selected.is_none());
        assert!(!back.opens_in_editor);
    }

    #[test]
    fn no_file_reads_as_an_empty_view() {
        let dir = scratch("missing");
        let back = load(&dir);

        assert!(back.document.is_none());
    }
}
