mod support;

use std::thread::sleep;
use std::time::Duration;

use freya::prelude::{CursorIcon, Key, NamedKey};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use support::{
    Server, answers, begin, click, eventually_labels, right_click, runner, settle, shot, shows,
    temp_dir, until,
};

fn published(dir: &std::path::Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

#[test]
fn a_document_in_a_folder_sits_under_it() {
    shows(
        "A folder holds its documents: folding the folder hides them, unfolding brings them back.",
    );

    let dir = temp_dir("organise-nest");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (_work, _document) = sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");

        let document = http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("a new document");

        (folder.id, document.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    shot(&mut test);
    let labels = eventually_labels(&mut test, "the folder in the tree", |labels| {
        labels.contains("Work")
    });

    // A closed folder shows the folder and nothing under it.
    assert!(!labels.contains("Plan"), "{labels}");
    shot(&mut test);

    click(&mut test, "Work");
    eventually_labels(&mut test, "the document under the open folder", |labels| {
        labels.contains("Plan")
    });

    // The document sits under the folder's name, past the room its chevron takes.
    let folder_x = support::left_of(&mut test, "Work").expect("the folder name");
    let document_x = support::left_of(&mut test, "Plan").expect("the document name");

    assert_eq!(folder_x, document_x, "{folder_x} != {document_x}");
    shot(&mut test);

    // A second press inside 400 ms would read as a double click and open the name instead.
    sleep(Duration::from_millis(500));
    click(&mut test, "Work");
    let labels = eventually_labels(&mut test, "the folder folded again", |labels| {
        !labels.contains("Plan")
    });
    assert!(labels.contains("Work"), "{labels}");

    // The delete dialog names what the folder holds, and Escape calls it off.
    sleep(Duration::from_millis(500));
    right_click(&mut test, "Work");
    click(&mut test, text(Message::Delete).as_ref());
    support::eventually(&mut test, "the count in the dialog", |screen| {
        screen.contains(text(Message::DeleteFolderDocuments { count: 1 }).as_ref())
    });
    shot(&mut test);

    test.press_key(Key::Named(NamedKey::Escape));
    support::eventually(&mut test, "the dialog to close", |screen| {
        !screen.contains(text(Message::DeleteFolderDocuments { count: 1 }).as_ref())
    });

    let kept = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert_eq!(kept.len(), 1);

    drop(server);
}

#[test]
fn dismissing_a_new_row_leaves_nothing_behind() {
    shows(
        "Escape on a row that was never named removes it, so no stray Untitled is left in the tree.",
    );

    let dir = temp_dir("organise-escape");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    shot(&mut test);
    eventually_labels(&mut test, "the empty workspace", |labels| {
        labels.contains(text(Message::EmptyList).as_ref())
    });

    click(&mut test, text(Message::NewDocument).as_ref());
    support::eventually(&mut test, "the new row", |screen| {
        screen.contains("Untitled")
    });
    shot(&mut test);

    test.press_key(Key::Named(NamedKey::Escape));

    let labels = eventually_labels(&mut test, "the row to go", |labels| {
        !labels.contains("Untitled")
    });
    assert!(
        labels.contains(text(Message::EmptyList).as_ref()),
        "{labels}"
    );

    let listed = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert!(listed.is_empty(), "{listed:?}");
    shot(&mut test);

    drop(server);
}

#[test]
fn a_name_lands_when_the_person_moves_away() {
    shows("A typed name is saved when the person clicks away, not only on Enter.");

    let dir = temp_dir("organise-blur");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
        http::documents::create(&base, "Notes", None)
            .await
            .expect("a second document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    shot(&mut test);
    eventually_labels(&mut test, "both documents", |labels| {
        labels.contains("Plan") && labels.contains("Notes")
    });

    right_click(&mut test, "Plan");
    click(&mut test, text(Message::Rename).as_ref());
    settle(&mut test);

    test.write_text("Roadmap");
    click(&mut test, "Notes");
    shot(&mut test);

    eventually_labels(&mut test, "the typed name in the tree", |labels| {
        labels.contains("Roadmap")
    });

    let listed = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    let titles: Vec<String> = listed.iter().map(|one| one.title.clone()).collect();

    assert!(titles.contains(&"Roadmap".to_string()), "{titles:?}");
    shot(&mut test);

    drop(server);
}

#[test]
fn hovering_a_row_shows_where_it_sits() {
    shows(
        "Point at a row and the guides under its folders show; point away and the tree goes quiet.",
    );

    let dir = temp_dir("organise-hover");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let outer = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        let inner = http::folders::create(&base, "Inner", Some(&outer.id))
            .await
            .expect("the child folder");

        http::documents::create(&base, "Deep", Some(&inner.id))
            .await
            .expect("the deep document");
        http::documents::create(&base, "Plan", Some(&outer.id))
            .await
            .expect("the document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    shot(&mut test);
    eventually_labels(&mut test, "the tree", |labels| labels.contains("Work"));

    click(&mut test, "Work");
    eventually_labels(&mut test, "the child folder", |labels| {
        labels.contains("Inner")
    });
    click(&mut test, "Inner");
    eventually_labels(&mut test, "the deep document", |labels| {
        labels.contains("Deep")
    });
    shot(&mut test);

    let deep = support::point(&mut test, "Deep").expect("the deep row");
    test.move_cursor(deep);
    support::settle(&mut test);
    shot(&mut test);

    // Both kinds of row offer a hand, because both can be carried.
    let plan = support::point(&mut test, "Plan").expect("the document row");
    test.move_cursor(plan);
    support::settle(&mut test);

    assert_eq!(test.cursor_icon(), CursorIcon::Grab);

    let work = support::point(&mut test, "Work").expect("the folder row");
    test.move_cursor(work);
    support::settle(&mut test);

    assert_eq!(test.cursor_icon(), CursorIcon::Grab);

    test.move_cursor((500., 400.));
    support::settle(&mut test);
    shot(&mut test);

    drop(server);
}

#[test]
fn a_new_row_lands_where_the_selection_points() {
    shows(
        "Pick a folder and the header buttons make rows inside it; pick a document and they make rows beside it.",
    );

    let dir = temp_dir("organise-target");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (work, root) = sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        let inside = http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("the document");
        let alone = http::documents::create(&base, "Root", None)
            .await
            .expect("the root document");

        (folder.id, (inside.id, alone.id))
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    shot(&mut test);
    eventually_labels(&mut test, "the tree", |labels| {
        labels.contains("Work") && labels.contains("Root")
    });

    // A folder is selected: both buttons work one level below it.
    click(&mut test, "Work");
    support::press_label(&mut test, text(Message::NewDocument).as_ref());
    support::settle(&mut test);
    test.write_text("Note");
    test.press_key(Key::Named(NamedKey::Enter));

    until(&mut test, "the document inside Work", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;

        stored
            .iter()
            .find(|one| one.title == "Note")
            .filter(|one| one.folder_id.as_ref() == Some(&work))
            .map(|_| ())
    });
    shot(&mut test);

    support::press_label(&mut test, text(Message::NewFolder).as_ref());
    support::settle(&mut test);
    test.write_text("Chapter");
    test.press_key(Key::Named(NamedKey::Enter));

    until(&mut test, "the folder inside Work", || {
        let folders = sync::runtime()
            .block_on(async { http::folders::list(&base).await })
            .ok()?;

        folders
            .iter()
            .find(|one| one.name == "Chapter")
            .filter(|one| one.parent_id.as_ref() == Some(&work))
            .map(|_| ())
    });
    shot(&mut test);

    // A document is selected: the buttons work at its own level.
    click(&mut test, "Root");
    support::press_label(&mut test, text(Message::NewDocument).as_ref());
    support::settle(&mut test);
    test.write_text("Second root");
    test.press_key(Key::Named(NamedKey::Enter));

    until(&mut test, "the second root document", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;

        stored
            .iter()
            .find(|one| one.title == "Second root")
            .filter(|one| one.folder_id.is_none())
            .map(|_| ())
    });
    shot(&mut test);

    // Root stays where it was.
    assert!(root.1 != root.0);

    drop(server);
}
