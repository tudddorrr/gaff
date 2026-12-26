use super::{Notice, Retry, Where};

impl Notice {
    pub fn failure(at: Where, text: String, retry: Option<Retry>) -> Self {
        Self {
            at,
            text,
            retry,
            undo: false,
        }
    }

    pub fn undo(text: String) -> Self {
        Self {
            at: Where::Document,
            text,
            retry: None,
            undo: true,
        }
    }
}
