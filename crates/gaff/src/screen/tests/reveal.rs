use super::*;

#[test]
fn opening_a_document_opens_every_folder_over_it_on_its_first_open_and_on_a_tab_press() {
    let (mut rt, dir) = fixture("reveal");
    let s = &mut rt.state;
    let work: FolderId = "00000000-0000-4000-8000-000000000011".parse().unwrap();
    let notes: FolderId = "00000000-0000-4000-8000-000000000012".parse().unwrap();
    let other: FolderId = "00000000-0000-4000-8000-000000000013".parse().unwrap();
    let id: DocumentId = "00000000-0000-4000-8000-000000000014".parse().unwrap();

    s.folders = vec![
        Folder {
            id: work.clone(),
            parent_id: None,
            name: "Work".to_string(),
            position: 1.0,
        },
        Folder {
            id: notes.clone(),
            parent_id: Some(work.clone()),
            name: "Notes".to_string(),
            position: 1.0,
        },
        Folder {
            id: other.clone(),
            parent_id: None,
            name: "Archive".to_string(),
            position: 2.0,
        },
    ];
    s.documents = vec![Document {
        id: id.clone(),
        title: "Plan".to_string(),
        folder_id: Some(notes.clone()),
        position: 1.0,
    }];

    s.open_document(id.clone());

    assert!(
        s.is_expanded(&work),
        "the outer folder over the document stayed closed"
    );
    assert!(
        s.is_expanded(&notes),
        "the folder holding the document stayed closed"
    );
    assert!(!s.is_expanded(&other), "a folder beside the path opened");
    assert_eq!(s.scroll_row, Some(Row::Document(id.clone())));

    s.expanded.clear();
    s.scroll_row = None;
    s.open_document(id.clone());

    assert!(
        s.is_expanded(&work),
        "a tab press left the outer folder closed"
    );
    assert!(
        s.is_expanded(&notes),
        "a tab press left the folder holding the document closed"
    );
    assert_eq!(s.scroll_row, Some(Row::Document(id)));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}
