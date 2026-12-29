use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, drag_between, eventually, opened_links, press_label, published,
    read_boxes, runner, seed, settle, shows, temp_dir,
};
use gaff::http;
use gaff::sync;
use gaff::text::{Message, text};
use rune::{Key, Mods, PhysicalInput};

#[test]
fn a_document_link_picks_a_document_opens_it_and_edits_it() {
    shows(
        "The link box searches documents, writes a document link, opens it in a tab, and the hover card names the document.",
    );

    let dir = temp_dir("document-link-pick");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    let (plan, release) = sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");
        let plan = http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
        http::documents::create(&base, "Release archive", Some(&folder.id))
            .await
            .expect("a document");
        let release = http::documents::create(&base, "Release notes", Some(&folder.id))
            .await
            .expect("a document");

        (plan, release)
    });
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    support::click(&mut test, "Plan");
    settle(&mut test);
    assert_eq!(
        test.inner.state.open,
        Some(plan.id.clone()),
        "the plan did not open from the tree"
    );
    support::press_first_block(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 1, "the block did not draw as text: {boxes:?}");

    drag_between(&mut test, &boxes, (0, 0));
    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Link).as_ref())
    });

    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });
    support::keyboard_on(&mut test, "link-url", "the link address");

    test.write_text("zzzz");
    eventually(&mut test, "the no-match line", |screen| {
        screen.contains(text(Message::NoMatchingDocuments).as_ref())
    });

    let select_all: rune::Chord = "mod+a".parse().expect("the select all chord");
    support::press_keys(&mut test, select_all);
    test.write_text("Release");
    settle(&mut test);
    eventually(&mut test, "the matching documents", |screen| {
        screen.contains("Release archive")
            && screen.contains("Release notes")
            && screen.contains("Work")
    });

    test.press_key(Key::Down);
    test.press_key(Key::Up);
    test.press_key(Key::Down);
    test.press_key(Key::Enter);
    settle(&mut test);

    let url = format!("gaff://document/{}", release.id.as_str());

    assert_eq!(
        support::markdown(&test.inner.state),
        format!("[gamma]({url})"),
        "Enter did not write the picked document link"
    );

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    let on_link = (
        boxes[0][0] as f64 + 10.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );

    test.move_cursor(on_link);
    let shown = eventually(&mut test, "the document link card", |screen| {
        screen.contains("Release notes") && screen.contains(text(Message::CopyLink).as_ref())
    });
    assert!(
        !shown.contains("gaff://document"),
        "the link card showed the raw address: {shown}"
    );
    assert!(
        shown.contains(text(Message::Edit).as_ref()),
        "the link card had no Edit action: {shown}"
    );

    let card = support::boxes_by_key(&mut test, "link-hover")
        .into_iter()
        .next()
        .expect("the link card");
    test.move_cursor((card.0 + card.2 / 2.0, card.1 + card.3 / 2.0));
    settle(&mut test);
    press_label(&mut test, text(Message::Edit).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });

    assert_eq!(
        support::field_text(&mut test, text(Message::Link).as_ref()).as_deref(),
        Some("Release notes"),
        "editing a document link did not open on the document's title"
    );

    // Apply keeps the picked document behind the title in the field.
    press_label(&mut test, text(Message::Apply).as_ref());
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        format!("[gamma]({url})"),
        "Apply overwrote the document address with the title"
    );
    assert!(
        support::label_box(&mut test, text(Message::Apply).as_ref()).is_none(),
        "Apply left the link prompt standing"
    );

    // New words on a document link keep the document's address and its title.
    test.move_cursor(on_link);
    eventually(&mut test, "the document link card again", |screen| {
        screen.contains(text(Message::CopyLink).as_ref())
    });
    test.move_cursor((card.0 + card.2 / 2.0, card.1 + card.3 / 2.0));
    settle(&mut test);
    press_label(&mut test, text(Message::Edit).as_ref());
    eventually(&mut test, "the link prompt for the words", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });
    assert_eq!(
        support::field_text(&mut test, text(Message::LinkText).as_ref()).as_deref(),
        Some("gamma"),
        "editing a document link did not open on the link's words"
    );
    test.press_key(Key::Tab);
    support::keyboard_on(&mut test, "link-text", "the link words");
    let select_all: rune::Chord = "mod+a".parse().expect("the select all chord");
    support::press_keys(&mut test, select_all);
    test.write_text("the plan");
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        format!("[the plan]({url})"),
        "new words changed the document link's address"
    );
    assert!(
        test.inner
            .state
            .documents
            .iter()
            .any(|document| document.title == "Release notes"),
        "new words renamed the document"
    );

    // Pressing the document row also keeps the address.
    test.move_cursor(on_link);
    eventually(&mut test, "the document link card again", |screen| {
        screen.contains(text(Message::CopyLink).as_ref())
    });
    test.move_cursor((card.0 + card.2 / 2.0, card.1 + card.3 / 2.0));
    settle(&mut test);
    press_label(&mut test, text(Message::Edit).as_ref());
    eventually(&mut test, "the link prompt again", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });
    let row = support::boxes_by_key(&mut test, &format!("link-hit/{}", release.id.as_str()))
        .into_iter()
        .next()
        .expect("the document row in the link prompt");
    test.click_cursor((row.0 + row.2 / 2.0, row.1 + row.3 / 2.0));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        format!("[the plan]({url})"),
        "a press on the document row wrote the title instead of the address"
    );

    // A modifier press puts the caret in the words instead of opening the document.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let command = Mods {
        cmd: true,
        ..Mods::default()
    };
    test.inner.physical_input(PhysicalInput::Modifiers(command));
    test.click_cursor(on_link);
    settle(&mut test);
    test.inner
        .physical_input(PhysicalInput::Modifiers(Mods::default()));
    test.inner.frame(0.0);
    assert_eq!(
        test.inner.state.open,
        Some(plan.id.clone()),
        "a modifier press on a document link opened the document"
    );
    assert!(
        test.inner.state.focused_block.is_some(),
        "a modifier press on a document link did not place the caret in the block"
    );

    // A plain press opens the linked document in a tab, not the system browser.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    test.click_cursor(on_link);
    let opened = eventually(&mut test, "the linked document", |screen| {
        screen.contains("Release notes")
    });
    assert!(opened.contains("Release notes"), "{opened}");
    assert_eq!(
        test.inner.state.open,
        Some(release.id.clone()),
        "a plain press did not open the linked document"
    );
    assert!(
        test.inner.state.tabs.contains(&release.id),
        "the linked document did not open in a tab"
    );
    assert!(
        opened_links(&mut test).is_empty(),
        "a document link went to the system browser"
    );

    drop(server);
}

#[test]
fn a_missing_document_link_names_itself_and_says_so_when_pressed() {
    shows(
        "A link whose document is gone shows Missing document on hover, and a press says it is not on this device.",
    );

    let dir = temp_dir("document-link-missing");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let plan = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list")
        .into_iter()
        .find(|document| document.title == "Plan")
        .expect("the plan");
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    let missing = "11111111-1111-4111-8111-111111111111";

    test.write_text(format!("[gone](gaff://document/{missing})"));
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 1, "the link did not draw as text: {boxes:?}");
    let on_link = (
        boxes[0][0] as f64 + 10.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );

    test.move_cursor(on_link);
    let shown = eventually(&mut test, "the missing document card", |screen| {
        screen.contains(text(Message::MissingDocument).as_ref())
    });
    assert!(
        shown.contains(text(Message::CopyLink).as_ref()),
        "the missing document card had no Copy action: {shown}"
    );

    test.click_cursor(on_link);
    settle(&mut test);
    eventually(&mut test, "the missing document notice", |screen| {
        screen.contains(text(Message::MissingDocumentNotice).as_ref())
    });
    assert_eq!(
        test.inner.state.open,
        Some(plan.id),
        "a press on a missing document link opened another document"
    );
    assert_eq!(
        test.inner.state.focused_block, None,
        "a press on a missing document link moved the caret into the block"
    );
    assert!(
        opened_links(&mut test).is_empty(),
        "a missing document link went to the system browser"
    );

    drop(server);
}
