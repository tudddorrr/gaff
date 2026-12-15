use crate::support;

use crate::support::{
    Server, answers, begin, click, eventually, eventually_labels, point, press_chord, runner,
    settle, shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::keys::Action;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

// The letter a maker chord carries, which must never reach the document.
const NEW_DOCUMENT_LETTER: &str = "n";

fn published(dir: &std::path::Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

#[test]
fn a_new_document_opens_its_name_for_typing() {
    shows("One button makes a document, and the keyboard names it without a second click.");

    let dir = temp_dir("naming-new");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    click(&mut test, text(Message::NewDocument).as_ref());
    eventually(&mut test, "the new row", |screen| {
        screen.contains("Untitled")
    });
    settle(&mut test);

    test.write_text("Notes");
    test.press_key(Key::Enter);

    eventually_labels(&mut test, "the typed name in the tree", |labels| {
        labels.contains("Notes")
    });

    // The name stands in the title above the body, and the body opens empty.
    eventually(&mut test, "the name in the title", |screen| {
        screen.contains("Notes")
    });
    settle(&mut test);
    assert_eq!(test.inner.state.title.text, "Notes");
    assert_eq!(support::markdown(&test.inner.state), "");

    let listed = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert_eq!(
        listed
            .iter()
            .map(|one| one.title.clone())
            .collect::<Vec<_>>(),
        ["Notes"]
    );

    drop(server);
}

#[test]
fn a_row_renames_from_its_chord() {
    shows("The chord the menu shows opens the name with no menu open.");

    let dir = temp_dir("naming-chord");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the row in the tree", |screen| {
        screen.contains("Plan")
    });

    click(&mut test, "Plan");
    settle(&mut test);

    press_chord(&mut test, Action::Rename);
    settle(&mut test);

    test.write_text("Roadmap");
    test.press_key(Key::Enter);

    eventually_labels(&mut test, "the new name in the tree", |labels| {
        labels.contains("Roadmap") && !labels.contains("Plan")
    });

    // A document made elsewhere keeps its body: a rename only moves the row.
    let pane = support::paragraphs(&mut test).join("");
    assert!(!pane.contains("# Roadmap"), "{pane}");

    let listed = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert_eq!(
        listed
            .iter()
            .map(|one| one.title.clone())
            .collect::<Vec<_>>(),
        ["Roadmap"]
    );

    drop(server);
}

#[test]
fn a_name_that_loses_the_keyboard_keeps_the_old_one() {
    shows("A folder open for typing goes back to its name when the page takes the keyboard.");

    let dir = temp_dir("naming-blur");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the folder in the tree", |screen| {
        screen.contains("Work")
    });

    let at = point(&mut test, "Work").expect("the folder row");
    test.click_cursor(at);
    test.click_cursor(at);
    settle(&mut test);

    test.write_text("Build");
    settle(&mut test);

    // A press in the page moves the keyboard out of the row.
    test.click_cursor((400., 300.));
    settle(&mut test);

    eventually_labels(&mut test, "the name the row came with", |labels| {
        labels.contains("Work") && !labels.contains("Build")
    });

    let listed = sync::runtime()
        .block_on(async { http::folders::list(&base).await })
        .expect("the folder list");
    assert_eq!(
        listed
            .iter()
            .map(|one| one.name.clone())
            .collect::<Vec<_>>(),
        ["Work"]
    );

    drop(server);
}

#[test]
fn a_folder_renamed_keeps_what_it_holds() {
    shows("A folder takes a new name from its chord, and what it holds stays in sight.");

    let dir = temp_dir("naming-folder");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");

        http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("a document inside it");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the folder in the tree", |screen| {
        screen.contains("Work")
    });

    // The row opens its folder, so what it holds comes into sight.
    click(&mut test, "Work");
    eventually(&mut test, "the document inside it", |screen| {
        screen.contains("Plan")
    });

    press_chord(&mut test, Action::Rename);
    settle(&mut test);

    // The name is open for typing and the folder still shows what it holds.
    eventually_labels(&mut test, "the folder open for typing", |labels| {
        labels.contains("Plan")
    });

    test.write_text("Build");
    eventually(&mut test, "the typed name in the field", |screen| {
        screen.contains("Build")
    });
    test.press_key(Key::Enter);
    settle(&mut test);

    eventually_labels(&mut test, "the folder and what it holds", |labels| {
        labels.contains("Build") && labels.contains("Plan") && !labels.contains("Work")
    });

    let listed = sync::runtime()
        .block_on(async { http::folders::list(&base).await })
        .expect("the folder list");
    assert_eq!(
        listed
            .iter()
            .map(|one| one.name.clone())
            .collect::<Vec<_>>(),
        ["Build"]
    );

    drop(server);
}

#[test]
fn a_maker_chord_answers_while_the_document_field_types() {
    shows(
        "The document field hands a chord to the window, so the maker runs and the letter is not typed.",
    );

    let dir = temp_dir("naming-maker-chord");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the row in the tree", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);

    press_chord(&mut test, Action::NewDocument);

    let listed = support::until(&mut test, "the second document", || {
        let listed = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;

        (listed.len() == 2).then_some(listed)
    });

    assert_eq!(listed.len(), 2);

    let typed = support::paragraphs(&mut test)
        .into_iter()
        .filter(|line| line == NEW_DOCUMENT_LETTER)
        .count();
    assert_eq!(typed, 0, "the chord typed the letter into the body");

    drop(server);
}

#[test]
fn a_chord_stays_quiet_while_the_name_field_holds_the_keyboard() {
    shows("A name being typed keeps the keyboard: a chord waits until the name is settled.");

    let dir = temp_dir("naming-quiet-chord");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    click(&mut test, text(Message::NewDocument).as_ref());
    settle(&mut test);

    // The chord stays quiet only while the title field holds the keyboard, so the flow waits for it.
    support::keyboard(&mut test, "the title field");

    press_chord(&mut test, Action::NewDocument);
    settle(&mut test);

    let stored = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert_eq!(stored.len(), 1, "the chord made a second document");

    drop(server);
}

#[test]
fn a_body_that_repeats_the_name_gives_its_heading_up() {
    shows("A document whose body opens with its own name keeps the name in the title alone.");

    let dir = temp_dir("naming-title");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    click(&mut test, text(Message::NewDocument).as_ref());
    settle(&mut test);
    support::keyboard(&mut test, "the title field");
    test.write_text("Plan");
    test.press_key(Key::Enter);

    eventually_labels(&mut test, "the name in the tree", |labels| {
        labels.contains("Plan")
    });

    // The shape every document had before the title section: the name as a heading over the body.
    settle(&mut test);
    test.write_text("# Plan");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("First line.");

    eventually(&mut test, "the body the person typed", |screen| {
        screen.contains("First line.")
    });
    assert_eq!(
        support::markdown(&test.inner.state),
        "# Plan\n\nFirst line."
    );

    // Another document, then back: the text comes back with the heading taken off the top, and
    // the title is where the name stands.
    click(&mut test, text(Message::NewDocument).as_ref());
    settle(&mut test);
    click(&mut test, "Plan");

    eventually(&mut test, "the body under the title", |screen| {
        screen.contains("First line.")
    });
    settle(&mut test);

    assert_eq!(test.inner.state.title.text, "Plan");
    assert_eq!(support::markdown(&test.inner.state), "First line.");

    // The surviving block holds the keyboard, so typing goes on without a press.
    let first = test
        .inner
        .state
        .blocks
        .first()
        .expect("the first block")
        .id
        .clone();
    assert_eq!(test.inner.state.focused_block, Some(first));
    test.press_key(Key::End);
    test.write_text(" More");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "First line. More");

    drop(server);
}

#[test]
fn a_body_of_only_the_name_becomes_one_empty_block_that_takes_type() {
    shows(
        "A document whose whole body is its own name opens as one empty block that takes typing.",
    );

    let dir = temp_dir("naming-only-heading");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    click(&mut test, text(Message::NewDocument).as_ref());
    settle(&mut test);
    support::keyboard(&mut test, "the title field");
    test.write_text("Plan");
    test.press_key(Key::Enter);

    eventually_labels(&mut test, "the name in the tree", |labels| {
        labels.contains("Plan")
    });

    settle(&mut test);
    test.write_text("# Plan");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "# Plan");

    // Another document, then back: the only heading goes and one empty block stands in its place.
    click(&mut test, text(Message::NewDocument).as_ref());
    settle(&mut test);
    click(&mut test, "Plan");
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");
    let only = test
        .inner
        .state
        .blocks
        .first()
        .expect("the empty block")
        .id
        .clone();
    assert_eq!(test.inner.state.focused_block, Some(only));

    test.write_text("Fresh");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "Fresh");

    drop(server);
}
