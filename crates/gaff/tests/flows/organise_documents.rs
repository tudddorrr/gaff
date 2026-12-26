use crate::support;

use crate::support::{
    Server, begin, click, eventually, eventually_key, eventually_labels, press_chord, press_label,
    published, runner, seed, settle, shows, temp_dir, tree_eventually, until, when,
};
use gaff::http;
use gaff::keys::Action;
use gaff::sync;
use gaff::text::{Message, text};
use rune::{Key, PopupEntry};

#[test]
fn a_document_in_a_folder_sits_under_it() {
    shows(
        "A folder holds its documents: folding the folder hides them, unfolding brings them back.",
    );

    let dir = temp_dir("organise-nest");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");

        http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    // The window opens the first document and its folder, so the document sits one level inside.
    tree_eventually(&mut test, "the folder and its document", |labels| {
        labels.contains("Work") && labels.contains("Plan")
    });

    let folder_x = support::left_of(&mut test, "Work").expect("the folder name");
    let document_x = support::left_of(&mut test, "Plan").expect("the document name");

    assert_eq!(
        document_x,
        folder_x + gaff::theme::INDENT as f64,
        "a level inside steps in once"
    );

    // Folding the folder hides its documents, and unfolding brings them back.
    support::click(&mut test, "Work");
    let labels = tree_eventually(&mut test, "the folder folded", |labels| {
        labels.contains("Work") && !labels.contains("Plan")
    });
    assert!(labels.contains("Work"), "{labels}");

    support::click(&mut test, "Work");
    tree_eventually(&mut test, "the document under the open folder", |labels| {
        labels.contains("Plan")
    });

    drop(server);
}

#[test]
fn right_clicking_a_document_opens_its_menu() {
    shows("Right-clicking a document opens Rename and Delete at the pointer.");

    let dir = temp_dir("organise-document-menu");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    tree_eventually(&mut test, "the document in the tree", |labels| {
        labels.contains("Plan")
    });

    support::right_click(&mut test, "Plan");
    test.sync_and_update();

    let menu = test.popup_menu().expect("a document's menu");
    let ids: Vec<&str> = menu
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            PopupEntry::Item(item) => Some(item.id()),
            _ => None,
        })
        .collect();

    assert_eq!(ids, ["rename", "delete"]);

    drop(server);
}

#[test]
fn the_delete_dialog_names_what_a_folder_holds() {
    shows("Deleting a folder names the documents it holds, and Escape calls the dialog off.");

    let dir = temp_dir("organise-folder-delete");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");

        http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    tree_eventually(&mut test, "the folder in the tree", |labels| {
        labels.contains("Work")
    });

    click(&mut test, "Work");
    press_chord(&mut test, Action::Delete);

    eventually(&mut test, "the count in the dialog", |screen| {
        screen.contains(text(Message::DeleteFolderDocuments { count: 1 }).as_ref())
    });

    test.press_key(Key::Escape);
    eventually(&mut test, "the dialog to close", |screen| {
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

    // Fold the folder when it is already open, so the presses below start from closed.
    if support::tree_shows(&mut test, "Chapter")
        || support::tree_shows(&mut test, "Plan")
        || support::tree_shows(&mut test, "Leaf")
    {
        click(&mut test, "Work");
        tree_eventually(&mut test, "the folded folder", |labels| {
            !labels.contains("Chapter") && !labels.contains("Plan") && !labels.contains("Leaf")
        });
    }

    click(&mut test, "Work");
    eventually_labels(&mut test, "the rows inside Work", |labels| {
        labels.contains("Chapter")
    });

    // Fold the folder when it is already open, so the press below opens it.
    if support::tree_shows(&mut test, "Leaf") {
        click(&mut test, "Chapter");
        tree_eventually(&mut test, "the folder folded", |labels| {
            !labels.contains("Leaf")
        });
    }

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

    test.press_key(Key::Escape);

    // The row goes first, and the pane names the empty tree a frame or two after the list comes back.
    let labels = eventually_labels(&mut test, "the empty tree", |labels| {
        labels.contains(text(Message::EmptyList).as_ref())
    });
    assert!(!labels.contains("Untitled"), "{labels}");
    // The tab goes with the row: no bar names a document the server does not hold.
    let close = text(Message::CloseTab {
        name: "Untitled".to_owned(),
    });
    assert!(
        support::point_by_label(&mut test, close.as_ref()).is_none(),
        "the bar kept a tab with no document behind it"
    );
    assert!(
        support::point_by_label(&mut test, text(Message::NewDocument).as_ref()).is_some(),
        "the bar lost its maker when the row left"
    );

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

    // The chord acts on the selected row, so the person picks one first.
    click(&mut test, "Plan");
    press_chord(&mut test, Action::Rename);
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
fn a_new_row_lands_where_the_selection_points() {
    shows(
        "Pick a folder and the header buttons make rows inside it; pick a document and they make rows beside it.",
    );

    let dir = temp_dir("organise-target");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    let (work, root) = sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("the document");
        let alone = http::documents::create(&base, "Root", None)
            .await
            .expect("the root document");

        (folder.id, alone.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the tree", |labels| {
        labels.contains("Work") && labels.contains("Root")
    });

    // A folder is selected: both buttons work one level below it.
    click(&mut test, "Work");
    support::press_label(&mut test, text(Message::NewDocument).as_ref());
    support::keyboard_on(&mut test, "doc-title", "the title field");
    test.write_text("Note");
    test.press_key(Key::Enter);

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
    support::keyboard_on(&mut test, "rename", "the folder name field");
    test.write_text("Chapter");
    test.press_key(Key::Enter);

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
    support::keyboard_on(&mut test, "doc-title", "the title field");
    test.write_text("Second root");
    test.press_key(Key::Enter);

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

    // Root stays at the top level while the rows made inside Work land under it.
    let stored = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    assert!(
        stored
            .iter()
            .any(|one| one.id == root && one.folder_id.is_none()),
        "the root document moved: {stored:?}"
    );
    let labels = tree_eventually(&mut test, "the root row in the tree", |labels| {
        labels.contains("Root")
    });
    assert!(labels.contains("Root"), "{labels}");

    drop(server);
}

#[test]
fn a_maker_chord_lands_in_the_selected_folder() {
    shows("The maker chord reads the selection like the header button does.");

    let dir = temp_dir("organise-chord");
    let server = Server::spawn(&dir);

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
fn a_search_finds_a_document_and_opens_it() {
    shows(
        "The bar's search lists the documents that match, with the folders that hold them, and Enter opens one.",
    );

    let dir = temp_dir("organise-search");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        // A folder inside the first, so the palette has a path to read out.
        let notes = http::folders::create(&base, "Notes", Some(&work.id))
            .await
            .expect("the second folder");

        http::documents::create(&base, "Plan", Some(&notes.id))
            .await
            .expect("a document inside the second");
        http::documents::create(&base, "Ideas", Some(&work.id))
            .await
            .expect("a document beside the second");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Work"));

    // Close the tree so the palette finds a document a closed folder hides.
    support::click(&mut test, "Work");
    tree_eventually(&mut test, "the folder closed", |labels| {
        labels.contains("Work") && !labels.contains("Plan")
    });

    // The mark opens the palette with the field ready.
    press_label(&mut test, text(Message::SearchDocuments).as_ref());
    support::keyboard_on(&mut test, "palette-search", "the palette's field");
    test.write_text("plan");

    // The list finds the document and names the folder that holds it.
    when(&mut test, "the palette to list the match", |test| {
        support::point_by_label(test, "Plan").map(|_| ())
    });

    // The row shows every folder over the document, the outermost first.
    let listed = support::texts(&mut test).join("\n");

    assert!(
        listed.contains("Work / Notes"),
        "the palette does not name the folders that hold the document:\n{listed}"
    );

    // The tree stays as it was, so the palette found a document the closed folder hides.
    let tree = support::tree_labels(&mut test).join("\n");
    assert!(tree.contains("Work"), "the tree changed: {tree}");
    assert!(!tree.contains("Plan"), "the tree changed: {tree}");

    test.press_key(Key::Enter);

    // Enter opens the document and puts the palette away.
    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan") && !screen.contains("Work / Notes")
    });
    assert_eq!(
        support::field_text(&mut test, text(Message::Title).as_ref()).as_deref(),
        Some("Plan")
    );

    // The opened document opens the folders over it in the tree.
    tree_eventually(&mut test, "the opened path in the tree", |labels| {
        labels.contains("Work") && labels.contains("Notes") && labels.contains("Plan")
    });

    drop(server);
}

#[test]
fn a_search_finds_words_inside_a_document_and_lands_on_them() {
    shows(
        "The bar's search finds words in a document body, shows the matched line, and Enter lands the caret on the match.",
    );

    let dir = temp_dir("organise-search-body");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("The server keeps a copy.");
    test.press_key(Key::Enter);
    settle(&mut test);

    for line in 1..=20 {
        test.write_text(format!("Filler line {line}"));
        test.press_key(Key::Enter);
        settle(&mut test);
    }

    test.write_text("Read the sync notes.");
    eventually(&mut test, "the typed body", |screen| {
        screen.contains("Read the sync notes")
    });

    let plan = test
        .inner
        .state
        .documents
        .iter()
        .find(|document| document.title == "Plan")
        .expect("the Plan document")
        .id
        .clone();

    press_label(&mut test, text(Message::SearchDocuments).as_ref());
    support::keyboard_on(&mut test, "palette-search", "the palette's field");
    test.write_text("notes");

    eventually(&mut test, "the searching row", |screen| {
        screen.contains(text(Message::Searching).as_ref())
    });

    // The query is not in the document's name, so only the server's body match can list the row.
    let row = format!("hit/{}", plan.as_str());

    eventually_key(&mut test, &row, "the palette to list the body match");
    test.sync_and_update();
    let shown = test.inner.elements().into_iter().any(|info| {
        !info.exiting
            && info.path.contains("search-scrim/palette")
            && info
                .text
                .as_deref()
                .is_some_and(|text| text.contains("Read the sync notes"))
    });

    assert!(shown, "the palette row does not show the matched line");

    test.press_key(Key::Enter);
    settle(&mut test);

    let expected = gaff::theme::TOPBAR as f64
        + gaff::theme::space::XXXL as f64
        + gaff::theme::block::TEXT_BEFORE as f64;
    let top = support::block_text_box(&mut test, "Read the sync notes")
        .expect("the matched line in the pane")[1] as f64;

    assert!(
        (top - expected).abs() <= 8.0,
        "the match did not land at the top of the pane: {top} against {expected}"
    );

    let state = &test.inner.state;
    let target = state
        .blocks
        .iter()
        .find(|block| block.edit.text.contains("sync notes"))
        .expect("the matching block");

    assert_eq!(
        state.focused_block.as_deref(),
        Some(target.id.as_str()),
        "the caret did not land in the matching block"
    );
    assert_eq!(target.edit.focus, "Read the sync ".len());

    drop(server);
}

#[test]
fn a_second_document_takes_a_tab_of_its_own_and_the_mark_closes_it() {
    shows("Two documents stand in the bar at once, and the mark closes the one the pane shows.");

    let dir = temp_dir("bar-tabs");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
        http::documents::create(&base, "Ideas", None)
            .await
            .expect("a second document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both documents", |labels| {
        labels.contains("Plan") && labels.contains("Ideas")
    });

    click(&mut test, "Plan");
    click(&mut test, "Ideas");

    // A room that is opening is not news: switching documents never says it is reconnecting.
    for _ in 0..6 {
        let seen = support::screen(&mut test);
        assert!(
            !seen.contains(text(Message::Reconnecting).as_ref()),
            "a switch flashed the room's line: {seen}"
        );
        test.poll_n(std::time::Duration::from_millis(20), 1);
    }

    let close = text(Message::CloseTab {
        name: "Ideas".to_owned(),
    });
    // Both names stand in the bar at once.
    when(&mut test, "the second document to take a tab", |test| {
        support::point_by_label(test, close.as_ref()).map(|_| ())
    });

    press_label(&mut test, close.as_ref());

    when(&mut test, "the closed tab to leave the bar", |test| {
        support::point_by_label(test, close.as_ref())
            .is_none()
            .then_some(())
    });
    let plan = text(Message::CloseTab {
        name: "Plan".to_owned(),
    });
    assert!(
        support::point_by_label(&mut test, plan.as_ref()).is_some(),
        "the remaining tab lost its close mark"
    );
    assert_eq!(
        support::field_text(&mut test, text(Message::Title).as_ref()).as_deref(),
        Some("Plan")
    );
    assert!(
        support::point_by_label(&mut test, close.as_ref()).is_none(),
        "the closed tab still shows its mark"
    );

    drop(server);
}
