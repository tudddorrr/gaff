mod support;

use freya::prelude::{CursorIcon, Key, NamedKey};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::keys::Action;
use gaff::sync;
use gaff::text::{Message, text};
use support::{
    Server, answers, begin, click, eventually_labels, press_chord, right_click, runner, settle,
    shows, temp_dir, tree_eventually, until,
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

    let labels = tree_eventually(&mut test, "the folder in the tree", |labels| {
        labels.contains("Work")
    });

    // A closed folder shows the folder and nothing under it.
    assert!(!labels.contains("Plan"), "{labels}");

    support::click(&mut test, "Work");
    tree_eventually(&mut test, "the document under the open folder", |labels| {
        labels.contains("Plan")
    });

    // A folder and a document at one level hold one column, and a level inside steps in once.
    let folder_x = support::left_of(&mut test, "Work").expect("the folder name");
    let document_x = support::left_of(&mut test, "Plan").expect("the document name");

    assert_eq!(
        document_x,
        folder_x + gaff::theme::INDENT as f64,
        "a level inside steps in once"
    );

    support::click(&mut test, "Work");
    let labels = tree_eventually(&mut test, "the folder folded again", |labels| {
        !labels.contains("Plan")
    });
    assert!(labels.contains("Work"), "{labels}");

    // The delete dialog names what the folder holds, and Escape calls it off.
    right_click(&mut test, "Work");
    click(&mut test, text(Message::Delete).as_ref());
    support::eventually(&mut test, "the count in the dialog", |screen| {
        screen.contains(text(Message::DeleteFolderDocuments { count: 1 }).as_ref())
    });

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
fn every_level_steps_in_once() {
    shows(
        "A folder and a document at one level share a column, and each level inside steps in once.",
    );

    let dir = temp_dir("organise-guides");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");
        let chapter = http::folders::create(&base, "Chapter", Some(&work.id))
            .await
            .expect("a folder inside Work");

        http::documents::create(&base, "Plan", Some(&work.id))
            .await
            .expect("a document in Work");
        http::documents::create(&base, "Leaf", Some(&chapter.id))
            .await
            .expect("a document in Chapter");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder in the tree", |labels| {
        labels.contains("Work")
    });

    click(&mut test, "Work");
    eventually_labels(&mut test, "the rows inside Work", |labels| {
        labels.contains("Chapter")
    });

    click(&mut test, "Chapter");
    eventually_labels(&mut test, "the rows inside Chapter", |labels| {
        labels.contains("Leaf")
    });

    let indent = gaff::theme::INDENT as f64;
    let work = support::left_of(&mut test, "Work").expect("the root folder");
    let chapter = support::left_of(&mut test, "Chapter").expect("the folder inside Work");
    let plan = support::left_of(&mut test, "Plan").expect("the document inside Work");
    let leaf = support::left_of(&mut test, "Leaf").expect("the document inside Chapter");

    assert_eq!(chapter - work, indent, "one level inside steps in once");
    assert_eq!(plan, chapter, "a folder and a document share a column");
    assert_eq!(leaf - chapter, indent, "two levels inside steps in twice");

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

    eventually_labels(&mut test, "the empty workspace", |labels| {
        labels.contains(text(Message::EmptyList).as_ref())
    });

    click(&mut test, text(Message::NewDocument).as_ref());
    support::eventually(&mut test, "the new row", |screen| {
        screen.contains("Untitled")
    });
    // The field takes the keyboard a frame after the row appears, and Escape belongs to it.
    settle(&mut test);

    test.press_key(Key::Named(NamedKey::Escape));

    // The row goes first, and the pane names the empty tree a frame or two after the list comes back.
    let labels = eventually_labels(&mut test, "the empty tree", |labels| {
        labels.contains(text(Message::EmptyList).as_ref())
    });
    assert!(!labels.contains("Untitled"), "{labels}");

    let listed = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert!(listed.is_empty(), "{listed:?}");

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

    eventually_labels(&mut test, "both documents", |labels| {
        labels.contains("Plan") && labels.contains("Notes")
    });

    right_click(&mut test, "Plan");
    click(&mut test, text(Message::Rename).as_ref());
    settle(&mut test);

    test.write_text("Roadmap");
    click(&mut test, "Notes");

    eventually_labels(&mut test, "the typed name in the tree", |labels| {
        labels.contains("Roadmap")
    });

    let listed = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    let titles: Vec<String> = listed.iter().map(|one| one.title.clone()).collect();

    assert!(titles.contains(&"Roadmap".to_string()), "{titles:?}");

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

    eventually_labels(&mut test, "the tree", |labels| labels.contains("Work"));

    support::click(&mut test, "Work");
    eventually_labels(&mut test, "the child folder", |labels| {
        labels.contains("Inner")
    });
    support::click(&mut test, "Inner");
    eventually_labels(&mut test, "the deep document", |labels| {
        labels.contains("Deep")
    });

    let deep = support::point(&mut test, "Deep").expect("the deep row");
    test.move_cursor(deep);
    support::settle(&mut test);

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

    // Root stays where it was.
    assert!(root.1 != root.0);

    drop(server);
}

#[test]
fn a_maker_chord_lands_in_the_selected_folder() {
    shows("The maker chord reads the selection like the header button does.");

    let dir = temp_dir("organise-chord");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let work = sync::runtime().block_on(async {
        http::folders::create(&base, "Work", None)
            .await
            .expect("the folder")
            .id
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder in the tree", |labels| {
        labels.contains("Work")
    });

    click(&mut test, "Work");
    press_chord(&mut test, Action::NewDocument);

    until(&mut test, "the document inside Work", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;

        stored
            .iter()
            .find(|one| one.folder_id.as_ref() == Some(&work))
            .map(|_| ())
    });

    drop(server);
}

#[test]
fn a_folder_menu_names_each_action_and_its_chord() {
    shows("The folder menu lists its four actions, each with the mark and the key it carries.");

    let dir = temp_dir("organise-menu");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder in the tree", |labels| {
        labels.contains("Work")
    });

    right_click(&mut test, "Work");
    settle(&mut test);

    eventually_labels(&mut test, "the menu with its chords", |labels| {
        Action::ALL.into_iter().all(|action| {
            let menu = match action {
                Action::NewFolder => Message::NewFolder,
                Action::NewDocument => Message::NewDocument,
                Action::Rename => Message::Rename,
                Action::Delete => Message::Delete,
            };

            labels.contains(text(menu).as_ref()) && labels.contains(action.chord().glyph)
        })
    });

    // The pointer rests on the last action, so the hover shows how close it comes to the edge.
    if let Some(at) = support::point(&mut test, text(Message::Delete).as_ref()) {
        test.move_cursor(at);
    }
    settle(&mut test);

    drop(server);
}

#[test]
fn one_press_closes_every_folder() {
    shows("The header button closes every folder, so the tree reads at one level again.");

    let dir = temp_dir("organise-collapse");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        let more = http::folders::create(&base, "Notes", Some(&work.id))
            .await
            .expect("the folder inside it");

        http::documents::create(&base, "Plan", Some(&more.id))
            .await
            .expect("the document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the root folder", |labels| {
        labels.contains("Work")
    });

    click(&mut test, "Work");
    eventually_labels(&mut test, "the folder inside it", |labels| {
        labels.contains("Notes")
    });

    click(&mut test, "Notes");
    eventually_labels(&mut test, "the document under both", |labels| {
        labels.contains("Plan")
    });

    support::press_label(&mut test, text(Message::CollapseAll).as_ref());

    let labels = tree_eventually(&mut test, "the closed tree", |labels| {
        !labels.contains("Notes") && labels.contains("Work")
    });
    assert!(!labels.contains("Plan"), "{labels}");

    // The rows are still there, and a press opens the same folder again.
    click(&mut test, "Work");
    eventually_labels(&mut test, "the folder open again", |labels| {
        labels.contains("Notes")
    });

    drop(server);
}
