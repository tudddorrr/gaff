mod support;

use freya::prelude::{Key, NamedKey};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::keys::Action;
use gaff::sync;
use gaff::text::{Message, text};
use support::{
    Server, answers, begin, click, eventually, eventually_labels, point, press_chord, press_label,
    right_click, runner, settle, shows, temp_dir,
};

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
    test.press_key(Key::Named(NamedKey::Enter));

    eventually_labels(&mut test, "the typed name in the tree", |labels| {
        labels.contains("Notes")
    });

    // The body opens with the name it was just given. The pane shows it rendered, so the mark is
    // in the field behind Edit.
    press_label(&mut test, text(Message::Editor).as_ref());

    eventually(&mut test, "the heading in the pane", |screen| {
        screen.contains("# Notes")
    });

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
fn a_row_renames_from_its_menu() {
    shows("The menu opens the name of a row, and Enter keeps the new one.");

    let dir = temp_dir("naming-rename");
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

    right_click(&mut test, "Plan");
    click(&mut test, text(Message::Rename).as_ref());
    settle(&mut test);

    eventually(&mut test, "the row open for typing", |screen| {
        screen.contains("Plan")
    });

    test.write_text("Roadmap");
    test.press_key(Key::Named(NamedKey::Enter));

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
fn a_folder_named_from_its_menu_keeps_what_it_holds() {
    shows("A folder takes a new name from its menu, and what it holds stays in sight.");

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

    // The mark is the control that opens a folder, and it answers at once.
    click(&mut test, "Work");
    eventually(&mut test, "the document inside it", |screen| {
        screen.contains("Plan")
    });

    right_click(&mut test, "Work");
    click(&mut test, text(Message::Rename).as_ref());
    settle(&mut test);

    // The name is open for typing and the folder still shows what it holds.
    eventually_labels(&mut test, "the folder open for typing", |labels| {
        labels.contains("Plan") && !labels.contains("Work")
    });

    test.write_text("Build");
    test.press_key(Key::Named(NamedKey::Enter));
    settle(&mut test);

    eventually_labels(&mut test, "the folder and what it holds", |labels| {
        labels.contains("Build") && labels.contains("Plan")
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

    test.press_key(Key::Named(NamedKey::F2));
    settle(&mut test);

    test.write_text("Roadmap");
    test.press_key(Key::Named(NamedKey::Enter));

    eventually_labels(&mut test, "the new name in the tree", |labels| {
        labels.contains("Roadmap") && !labels.contains("Plan")
    });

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

    press_chord(&mut test, Action::NewDocument);
    settle(&mut test);

    let stored = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert_eq!(stored.len(), 1, "the chord made a second document");

    drop(server);
}
