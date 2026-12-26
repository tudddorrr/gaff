use super::*;

#[test]
fn editing_a_document_link_keeps_its_target_row_past_the_picker_cap() {
    let (mut rt, dir) = fixture("link-pin");
    let s = &mut rt.state;

    s.documents = (1..=10)
        .map(|at| Document {
            id: format!("00000000-0000-4000-8000-{at:012}")
                .parse()
                .expect("an id"),
            title: "Untitled".to_string(),
            folder_id: None,
            position: at as f64,
        })
        .collect();
    let target = s.documents[9].id.clone();
    let (hits, pick) = s.link_picker("Untitled", Some(&target));

    assert_eq!(hits.len(), crate::theme::HITS);
    assert_eq!(pick, Some(crate::theme::HITS - 1));
    assert_eq!(hits[crate::theme::HITS - 1].id, target);

    let (without, pick) = s.link_picker("Untitled", None);

    assert_eq!(without.len(), crate::theme::HITS);
    assert_eq!(pick, None);
    assert!(without.iter().all(|hit| hit.id != target));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}
