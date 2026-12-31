use super::*;

#[test]
fn the_title_gives_every_first_block_the_heading_gap_and_later_blocks_keep_their_air() {
    let (mut rt, dir) = fixture("title-air");
    let id: DocumentId = "7c2b1e5d-8f3a-4b6c-9d0e-2f3a4b5c6d7e".parse().unwrap();
    let s = &mut rt.state;

    s.base = Some("local".to_string());
    s.documents = vec![Document {
        id: id.clone(),
        title: "Plan".to_string(),
        folder_id: None,
        position: 1.0,
    }];
    s.open = Some(id.clone());
    s.tabs = vec![id];
    s.title = TextEdit::new("Plan");
    s.chat_open = false;
    s.focused_block = None;
    s.pending_focus = None;

    let block = |id: &str, kind: Block| LiveBlock {
        id: id.to_string(),
        kind,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(match kind {
            Block::Divider => "",
            _ => "Words",
        }),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };
    let kinds = [
        Block::Text,
        Block::Heading(1),
        Block::Heading(4),
        Block::Bullet,
        Block::Numbered,
        Block::Task(false),
        Block::Quote,
        Block::Code,
        Block::Table,
        Block::Image,
        Block::Video,
        Block::Divider,
    ];
    let keyed = |rt: &rune::Runtime<Screen>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|info| !info.exiting && info.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("no element keyed {key}"))
    };

    for kind in kinds {
        rt.state.blocks = vec![block("b0", kind), block("b1", Block::Text)];
        rt.invalidate();
        rt.frame(0.0);

        let title = keyed(&rt, "doc-title");
        let first = keyed(&rt, "wrap-b0");
        let gap = first.rect[1] - (title.rect[1] + title.rect[3]);
        let want = crate::theme::block::TEXT_AFTER + crate::theme::block::HEADING_BEFORE;

        assert!(
            (gap - want).abs() < 0.5,
            "{kind:?} first block stands {gap} under the title instead of {want}"
        );
        assert!(
            first.inset[1].abs() < 0.5,
            "{kind:?} first block carries {} of its own top air",
            first.inset[1]
        );
    }

    for kind in kinds {
        rt.state.blocks = vec![block("b0", Block::Text), block("b1", kind)];
        rt.invalidate();
        rt.frame(0.0);

        let first = keyed(&rt, "wrap-b0");

        if kind.is_list() {
            let lists = keyed(&rt, "lists-b1");

            assert!(
                (lists.rect[1] - (first.rect[1] + first.rect[3])).abs() < 0.5,
                "{kind:?} list stands off the block above it"
            );
            assert!(
                (lists.inset[1] - crate::theme::block::LIST_BEFORE).abs() < 0.5,
                "{kind:?} list carries {} of its own top air instead of {}",
                lists.inset[1],
                crate::theme::block::LIST_BEFORE
            );
            continue;
        }

        let second = keyed(&rt, "wrap-b1");
        let expected = match kind {
            Block::Heading(_) => crate::theme::block::HEADING_BEFORE,
            Block::Text => crate::theme::block::TEXT_BEFORE,
            _ => crate::theme::block::EMBED_BEFORE,
        };

        assert!(
            (second.inset[1] - expected).abs() < 0.5,
            "{kind:?} second block carries {} of its own top air instead of {expected}",
            second.inset[1]
        );
    }

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}
