use crate::support;

use std::path::Path;

use crate::support::{Server, answers, begin, eventually, runner, settle, shows, temp_dir};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};

fn seed(dir: &Path) -> (String, UserId) {
    let published = discovery::resolve(None, dir).expect("the server published itself");
    let base = published.http.clone();
    let user = published.user.clone().expect("a published user");

    sync::runtime().block_on(async {
        http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    (base, user)
}

#[test]
fn the_pane_holds_one_editable_surface_and_a_reopen_keeps_the_text() {
    shows(
        "The document is one editable surface. Typing lands in the room, and a reopen keeps the text.",
    );

    let dir = temp_dir("editor");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);
    let mut test = runner(start.clone());

    let listed = eventually(&mut test, "the tree in the sidebar", |screen| {
        screen.contains("Work") && screen.contains("Plan")
    });
    assert!(
        !listed.contains(text(Message::NotAvailable).as_ref()),
        "{listed}"
    );

    // The pane takes the keyboard as soon as a document is open, so the first key writes.
    settle(&mut test);
    test.write_text("# Ship it\n\nHello");

    let typed = eventually(&mut test, "the typed text in the pane", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });
    // One surface: the mark the person typed stays where they typed it.
    assert!(typed.contains("# Ship it"), "{typed}");

    let lines = support::paragraphs(&mut test);

    assert!(lines.iter().any(|line| line == "# Ship it"), "{lines:?}");
    assert!(lines.iter().any(|line| line == "Hello"), "{lines:?}");

    drop(test);

    let mut again = runner(start);

    let screen = eventually(&mut again, "the text after a reopen", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });
    assert!(screen.contains("# Ship it"), "{screen}");

    drop(server);
}

#[test]
fn the_pane_scrolls_to_the_lines_outside_the_window() {
    shows("A long document scrolls in the pane, so the lines under the window come into view.");

    let dir = temp_dir("editor-scroll");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);

    let name = text(Message::Document).into_owned();
    let rest = support::field_box(&mut test, &name).expect("the pane");
    let body: String = (1..=60).map(|n| format!("line {n}\n")).collect();

    test.write_text(&body);

    eventually(&mut test, "the last line typed", |screen| {
        screen.contains("line 60")
    });

    // Typing at the bottom of a long document carries the pane with the caret.
    let scrolled = support::field_box(&mut test, &name).expect("the pane");

    assert!(
        scrolled.1 < rest.1 - 100.0,
        "the pane stayed at its head while the caret ran below the window: {rest:?} then {scrolled:?}"
    );

    // The wheel takes it back up to the first line.
    let at = (rest.0 + rest.2 / 2.0, 400.0);

    support::wheel(&mut test, at, 400.0);
    settle(&mut test);
    eprintln!("one wheel: {:?}", support::field_box(&mut test, &name));
    support::wheel(&mut test, at, 400.0);
    settle(&mut test);
    eprintln!("two wheels: {:?}", support::field_box(&mut test, &name));

    for info in test.inner.elements() {
        if info.rect[0] > 240.0 && info.rect[0] < 940.0 {
            eprintln!("{:?} {:?} {:?}", info.role, info.rect, info.key);
        }
    }
    let back = support::field_box(&mut test, &name).expect("the pane");

    assert!(
        (back.1 - rest.1).abs() < 1.0,
        "the wheel did not take the pane back to its head: {rest:?} then {back:?}"
    );

    drop(server);
}
