use super::live_agent::{tick_bar, tick_mark};
use super::*;

#[test]
fn a_mark_holds_half_a_second_then_fades_before_it_clears() {
    let mut mark = None;

    assert!(tick_mark(&mut mark, Some((0, Some("r1".to_string()))), 1.0));
    assert!(!tick_mark(&mut mark, None, 1.1));
    assert!(!tick_mark(&mut mark, None, 1.55));
    assert!(tick_mark(&mut mark, None, 1.61));

    let held = mark.as_ref().expect("the mark fades");

    assert_eq!(held.opacity, 1.0);
    assert!(tick_mark(&mut mark, None, 1.785));

    let fading = mark.as_ref().expect("the mark is still fading");

    assert!(
        (fading.opacity - 0.5).abs() < 0.01,
        "the mark stands at {} halfway through its fade",
        fading.opacity
    );

    assert!(tick_mark(&mut mark, None, 1.97));
    assert!(mark.is_none());
}

#[test]
fn the_agent_bar_rises_then_falls_over_its_slide_time() {
    let mut bar = None;
    let live = Some(("You".to_string(), Message::AgentThinking));

    assert!(tick_bar(&mut bar, live.clone(), 0.0));
    assert!(tick_bar(&mut bar, live.clone(), 0.14));

    let rising = bar.as_ref().expect("the bar is rising");

    assert!(
        rising.progress > 0.5 && rising.progress < 1.0,
        "the bar stands at {} halfway up",
        rising.progress
    );

    assert!(tick_bar(&mut bar, live, 0.3));
    assert_eq!(bar.as_ref().map(|view| view.progress), Some(1.0));

    assert!(tick_bar(&mut bar, None, 0.31));
    assert!(tick_bar(&mut bar, None, 0.45));

    let falling = bar.as_ref().expect("the bar is falling");

    assert!(
        falling.progress > 0.0 && falling.progress < 1.0,
        "the bar stands at {} halfway down",
        falling.progress
    );

    assert!(tick_bar(&mut bar, None, 0.7));
    assert!(bar.is_none());
}

fn fixture(name: &str) -> (rune::Runtime<Screen>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("gaff-screen-{}-{name}", std::process::id()));

    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch dir");

    let start = Start {
        server: None,
        user: None,
        data_dir: dir.clone(),
    };
    let rt = crate::ui::app(start).headless_runtime((1280., 720.), rune::Env::new(true, 1.0));

    (rt, dir)
}

#[test]
fn settling_an_empty_document_focuses_the_block_it_makes() {
    let (mut rt, dir) = fixture("settle");
    let s = &mut rt.state;

    s.blocks.clear();
    s.focused_block = None;
    s.pending_focus = None;

    assert!(s.settle_blocks());

    let id = s.blocks[0].id.clone();

    assert_eq!(s.focused_block.as_deref(), Some(id.as_str()));
    assert_eq!(s.pending_focus.as_deref(), Some(id.as_str()));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stored_block_applies_without_moving_the_caret() {
    let mut block = LiveBlock {
        id: "b1".to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        edit: TextEdit::new("hello"),
        region: None,
        owner: None,
        alt: None,
    };

    block.edit.set_caret(3);

    let stored = StoredBlock {
        id: "b1".to_string(),
        kind: "heading2".to_string(),
        text: "hello".to_string(),
        depth: 0,
        region: Some("r1".to_string()),
        owner: None,
        alt: None,
    };

    block.apply_stored(&stored);

    assert_eq!(block.kind, Block::Heading(2));
    assert_eq!(block.region.as_deref(), Some("r1"));
    assert_eq!(block.edit.focus, 3);

    let empty = StoredBlock {
        id: "b1".to_string(),
        kind: "unknown".to_string(),
        text: String::new(),
        depth: 0,
        region: None,
        owner: None,
        alt: None,
    };

    block.apply_stored(&empty);

    assert_eq!(block.kind, Block::Text);
    assert_eq!(block.raw_kind.as_deref(), Some("unknown"));
    assert_eq!(block.edit.text, "");
}

#[test]
fn a_tree_reload_clears_only_the_refresh_notice() {
    let (mut rt, dir) = fixture("notice");
    let s = &mut rt.state;

    s.notice = Some(Notice {
        at: Where::Form,
        text: "form".to_string(),
        retry: None,
    });
    s.dismiss_notice(&Retry::Refresh);
    assert!(s.notice.is_some());

    s.fail_request(Retry::Refresh, http::Error::Offline);
    s.dismiss_notice(&Retry::Refresh);
    assert!(s.notice.is_none());

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn opening_the_open_document_keeps_its_blocks() {
    let (mut rt, dir) = fixture("open");
    let s = &mut rt.state;
    let id: DocumentId = "7c2b1e5d-8f3a-4b6c-9d0e-2f3a4b5c6d7e".parse().unwrap();

    s.open = Some(id.clone());
    s.user = None;
    s.blocks = vec![LiveBlock {
        id: "b1".to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        edit: TextEdit::new("keep"),
        region: None,
        owner: None,
        alt: None,
    }];
    s.open_document(id.clone());

    assert_eq!(s.blocks.len(), 1);
    assert_eq!(s.blocks[0].edit.text, "keep");
    assert_eq!(s.selected, Some(Row::Document(id)));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn renaming_a_missing_row_does_nothing() {
    let (mut rt, dir) = fixture("rename");
    let s = &mut rt.state;
    let row = Row::Folder("6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b".parse().unwrap());

    s.start_rename(&row);

    assert!(s.renaming.is_none());

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_task_toggles_between_open_and_done() {
    let (mut rt, dir) = fixture("task");
    let s = &mut rt.state;

    s.blocks = vec![LiveBlock {
        id: "b1".to_string(),
        kind: Block::Task(false),
        raw_kind: None,
        depth: 2,
        edit: TextEdit::new("ship it"),
        region: None,
        owner: None,
        alt: None,
    }];

    s.toggle_task("b1");
    assert_eq!(s.blocks[0].kind, Block::Task(true));
    assert_eq!(s.blocks[0].depth, 2);

    s.toggle_task("b1");
    assert_eq!(s.blocks[0].kind, Block::Task(false));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_nested_list_selects_its_children_but_not_a_shallower_item() {
    let (mut rt, dir) = fixture("list-span");
    let s = &mut rt.state;

    s.blocks = vec![
        LiveBlock {
            id: "a".to_string(),
            kind: Block::Bullet,
            raw_kind: None,
            depth: 0,
            edit: TextEdit::new("top"),
            region: None,
            owner: None,
            alt: None,
        },
        LiveBlock {
            id: "b".to_string(),
            kind: Block::Bullet,
            raw_kind: None,
            depth: 1,
            edit: TextEdit::new("child"),
            region: None,
            owner: None,
            alt: None,
        },
        LiveBlock {
            id: "c".to_string(),
            kind: Block::Numbered,
            raw_kind: None,
            depth: 2,
            edit: TextEdit::new("grandchild"),
            region: None,
            owner: None,
            alt: None,
        },
        LiveBlock {
            id: "d".to_string(),
            kind: Block::Bullet,
            raw_kind: None,
            depth: 1,
            edit: TextEdit::new("sibling"),
            region: None,
            owner: None,
            alt: None,
        },
        LiveBlock {
            id: "e".to_string(),
            kind: Block::Numbered,
            raw_kind: None,
            depth: 0,
            edit: TextEdit::new("next list"),
            region: None,
            owner: None,
            alt: None,
        },
    ];

    assert_eq!(s.list_key("a").as_deref(), Some("list-a"));
    assert_eq!(s.list_key("b").as_deref(), Some("list-b"));
    assert_eq!(s.list_key("c").as_deref(), Some("list-c"));
    assert_eq!(s.list_key("d").as_deref(), Some("list-b"));
    assert_eq!(s.list_key("e").as_deref(), Some("list-e"));
    assert!(!s.list_single("b"));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_list_whose_parents_are_gone_keeps_its_own_key() {
    let (mut rt, dir) = fixture("list-orphan");
    let s = &mut rt.state;

    s.blocks = vec![
        LiveBlock {
            id: "c".to_string(),
            kind: Block::Bullet,
            raw_kind: None,
            depth: 2,
            edit: TextEdit::new("deep"),
            region: None,
            owner: None,
            alt: None,
        },
        LiveBlock {
            id: "d".to_string(),
            kind: Block::Bullet,
            raw_kind: None,
            depth: 1,
            edit: TextEdit::new("shallower"),
            region: None,
            owner: None,
            alt: None,
        },
    ];

    assert_eq!(s.list_key("c").as_deref(), Some("list-c"));
    assert_eq!(s.list_key("d").as_deref(), Some("list-d"));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn selected_list_items_shift_once_with_their_children() {
    let (mut rt, dir) = fixture("list-shift-selected");
    let s = &mut rt.state;

    s.blocks = ["x", "y", "a", "b", "c"]
        .into_iter()
        .zip([0u8, 1, 1, 2, 1])
        .map(|(id, depth)| LiveBlock {
            id: id.to_string(),
            kind: Block::Bullet,
            raw_kind: None,
            depth,
            edit: TextEdit::new(id),
            region: None,
            owner: None,
            alt: None,
        })
        .collect();
    s.chosen = ["a", "b"]
        .into_iter()
        .map(|id| Chosen {
            block: id.to_string(),
            from: 0,
            to: 1,
        })
        .collect();

    assert_eq!(s.shift_selected_lists(1), Some(true));
    assert_eq!(
        s.blocks.iter().map(|block| block.depth).collect::<Vec<_>>(),
        [0, 1, 2, 3, 1]
    );

    assert_eq!(s.shift_selected_lists(-1), Some(true));
    assert_eq!(
        s.blocks.iter().map(|block| block.depth).collect::<Vec<_>>(),
        [0, 1, 1, 2, 1]
    );

    s.chosen = vec![Chosen {
        block: "x".to_string(),
        from: 0,
        to: 1,
    }];
    assert_eq!(s.shift_selected_lists(-1), Some(false));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_heading_placeholder_space_leaves_the_history_digest_alone() {
    let heading = |text: &str| LiveBlock {
        id: "b1".to_string(),
        kind: Block::Heading(1),
        raw_kind: None,
        depth: 0,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
    };

    assert_eq!(
        Screen::committed_digest(&[heading("")]),
        Screen::committed_digest(&[heading(" ")])
    );
}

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
        edit: TextEdit::new(match kind {
            Block::Divider => "",
            _ => "Words",
        }),
        region: None,
        owner: None,
        alt: None,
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
