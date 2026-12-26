use crate::support;

use crate::support::{Server, begin, eventually, runner, seed, settle, shows, temp_dir};
use gaff::http;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn the_title_sits_close_to_its_first_block() {
    shows(
        "The title stands 48 tall at heading weight, with the same 28 px air a heading gets after a text block.",
    );

    let dir = temp_dir("editor-title-gap");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Notes", None)
            .await
            .expect("a second document");
    });
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("# Ship it");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Hello");

    eventually(&mut test, "the typed heading and line", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });

    let title = support::boxes_by_key(&mut test, "doc-title")
        .first()
        .copied()
        .expect("the title box");

    assert_eq!(
        title.3, 48.0,
        "the title box is {} tall instead of 48",
        title.3
    );

    let weight = test
        .inner
        .elements()
        .into_iter()
        .find(|info| {
            info.role == "textbox"
                && info.accessible_name.as_deref() == Some(text(Message::Title).as_ref())
        })
        .and_then(|info| info.text_style)
        .map(|style| style.weight)
        .expect("the title's text style");

    assert!(
        (weight - 600.0).abs() < 0.5,
        "the title draws at weight {weight} instead of a heading's 600"
    );

    let first = test.inner.state.blocks[0].id.clone();
    let block = support::boxes_by_key(&mut test, &format!("wrap-{first}"))
        .first()
        .copied()
        .expect("the first block's box");
    let gap = block.1 - (title.1 + title.3);

    let want = (gaff::theme::block::TEXT_AFTER + gaff::theme::block::HEADING_BEFORE) as f64;

    assert!(
        (gap - want).abs() < 0.5,
        "the first block stands {gap} under the title's box instead of {want}"
    );

    let words = support::block_text_box(&mut test, "Ship it").expect("the heading's words");
    let air = words[1] as f64 - block.1;

    assert!(
        air.abs() < 0.5,
        "the first heading carries {air} of its own top air under the title"
    );

    support::click(&mut test, "Notes");
    settle(&mut test);
    assert_eq!(
        support::field_text(&mut test, text(Message::Title).as_ref()).as_deref(),
        Some("Notes")
    );
    support::press_first_block(&mut test);
    test.write_text("Hello");
    eventually(&mut test, "the typed line", |screen| {
        screen.contains("Hello")
    });

    let title = support::boxes_by_key(&mut test, "doc-title")
        .first()
        .copied()
        .expect("the title box");
    let first = test.inner.state.blocks[0].id.clone();
    let block = support::boxes_by_key(&mut test, &format!("wrap-{first}"))
        .first()
        .copied()
        .expect("the first block's box");
    let gap = block.1 - (title.1 + title.3);

    assert!(
        (gap - want).abs() < 0.5,
        "a first text block stands {gap} under the title's box instead of {want}"
    );

    drop(server);
}
