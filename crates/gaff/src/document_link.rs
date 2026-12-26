use crate::ids::DocumentId;

const PREFIX: &str = "gaff://document/";

/// The address a document link stores, so the link survives a rename.
pub(crate) fn address(id: &DocumentId) -> String {
    format!("{PREFIX}{}", id.as_str())
}

/// The document a link points at, when its address is a document link.
pub(crate) fn target(url: &str) -> Option<DocumentId> {
    url.strip_prefix(PREFIX)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_link_round_trips_and_rejects_other_addresses() {
        let id: DocumentId = "7c2b1e5d-8f3a-4b6c-9d0e-2f3a4b5c6d7e".parse().unwrap();
        let url = address(&id);

        assert_eq!(url, "gaff://document/7c2b1e5d-8f3a-4b6c-9d0e-2f3a4b5c6d7e");
        assert_eq!(target(&url), Some(id));
        assert_eq!(target("https://example.test"), None);
        assert_eq!(target("gaff://document/not-a-uuid"), None);
        assert_eq!(
            target("gaff://other/7c2b1e5d-8f3a-4b6c-9d0e-2f3a4b5c6d7e"),
            None
        );
    }
}
