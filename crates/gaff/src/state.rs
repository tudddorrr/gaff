use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ids::DocumentId;

pub const FILE: &str = "state.json";

#[derive(Serialize, Deserialize)]
struct State {
    document: DocumentId,
}

pub fn last_document(dir: &Path) -> Option<DocumentId> {
    let text = fs::read_to_string(dir.join(FILE)).ok()?;
    let state: State = serde_json::from_str(&text).ok()?;

    Some(state.document)
}

pub fn remember(dir: &Path, document: DocumentId) {
    let Ok(text) = serde_json::to_string(&State { document }) else {
        return;
    };

    let _ = fs::write(dir.join(FILE), text);
}
