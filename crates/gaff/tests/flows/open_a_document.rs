use crate::support;

use crate::support::{
    Server, begin, boxes_by_key, click, pick_document, press_label, published, runner, shows,
    temp_dir, tree_eventually, when,
};
use gaff::http;
use gaff::ids::DocumentId;
use gaff::sync;
use gaff::text::{Message, text};
use gaff::theme::TOPBAR;

const WINDOW_HEIGHT: f64 = 720.;

#[test]
fn opening_a_document_opens_its_folders_and_scrolls_it_into_view() {
    shows(
        "A document opened from the search palette opens the folders over it and brings its row into view.",
    );

    let dir = temp_dir("open-scroll");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        for n in 1..=24 {
            http::folders::create(&base, &format!("Area {n:02}"), None)
                .await
                .expect("a filler folder");
        }

        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder over the document");
        let notes = http::folders::create(&base, "Notes", Some(&work.id))
            .await
            .expect("the folder holding the document");

        http::documents::create(&base, "Plan", Some(&notes.id))
            .await
            .expect("the document");

        let archive = http::folders::create(&base, "Archive", None)
            .await
            .expect("a folder beside the path");

        http::documents::create(&base, "Old note", Some(&archive.id))
            .await
            .expect("a document in the closed folder");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    tree_eventually(&mut test, "the boot document's opened path", |labels| {
        labels.contains("Work") && labels.contains("Notes") && labels.contains("Plan")
    });

    click(&mut test, "Work");
    tree_eventually(&mut test, "the folder closed over the document", |labels| {
        labels.contains("Work") && !labels.contains("Plan")
    });

    support::wheel(&mut test, (120., 300.), 6000.);
    tree_eventually(&mut test, "the top of the tree", |labels| {
        labels.contains("Area 01")
    });

    pick_document(&mut test, "plan", "Plan");

    // Opening the document opens both folders over it, and leaves a folder beside it closed.
    let labels = tree_eventually(
        &mut test,
        "the folders opened over the document",
        |labels| labels.contains("Work") && labels.contains("Notes") && labels.contains("Plan"),
    );
    assert!(
        labels.contains("Archive"),
        "the folder beside the path is gone: {labels}"
    );
    assert!(
        !labels.contains("Old note"),
        "a folder beside the path opened: {labels}"
    );

    // The tree scrolled the document's row into the window.
    when(&mut test, "the document's row in view", |test| {
        support::row_of(test, "Plan")
            .filter(|(_, y, _, h)| *y >= f64::from(TOPBAR) && y + h <= WINDOW_HEIGHT)
    });

    drop(server);
}

#[test]
fn a_tab_press_opens_the_folders_over_its_document_again() {
    shows("A press on a document's tab opens the folders over it again after they were closed.");

    let dir = temp_dir("open-tab");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    let plan: DocumentId = sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder over the document");
        let notes = http::folders::create(&base, "Notes", Some(&work.id))
            .await
            .expect("the folder holding the document");

        http::documents::create(&base, "Plan", Some(&notes.id))
            .await
            .expect("the document")
            .id
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    tree_eventually(&mut test, "the opened path in the tree", |labels| {
        labels.contains("Work") && labels.contains("Notes") && labels.contains("Plan")
    });

    click(&mut test, "Work");
    tree_eventually(&mut test, "the folder closed over the document", |labels| {
        labels.contains("Work") && !labels.contains("Plan")
    });

    let (x, y, w, h) = boxes_by_key(&mut test, &format!("tab/{}", plan.as_str()))
        .into_iter()
        .next()
        .expect("the document's tab");

    test.click_cursor((x + w / 2., y + h / 2.));

    tree_eventually(&mut test, "the path opened by the tab press", |labels| {
        labels.contains("Work") && labels.contains("Notes") && labels.contains("Plan")
    });

    drop(server);
}

#[test]
fn the_open_document_opens_its_folders_after_a_restart() {
    shows(
        "The app comes back with the open document's folders opened, even when it saved them closed.",
    );

    let dir = temp_dir("open-restart");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder over the document");
        let notes = http::folders::create(&base, "Notes", Some(&work.id))
            .await
            .expect("the folder holding the document");

        http::documents::create(&base, "Plan", Some(&notes.id))
            .await
            .expect("the document");
    });

    let start = begin(Some(&base), Some(user.as_str()), &dir);
    let mut first = runner(start.clone());

    tree_eventually(&mut first, "the closed folder", |labels| {
        labels.contains("Work")
    });

    tree_eventually(&mut first, "the opened path in the tree", |labels| {
        labels.contains("Work") && labels.contains("Notes") && labels.contains("Plan")
    });

    click(&mut first, "Work");
    tree_eventually(
        &mut first,
        "the folder closed over the open document",
        |labels| labels.contains("Work") && !labels.contains("Plan"),
    );

    drop(first);

    let mut again = runner(start);

    tree_eventually(&mut again, "the reopened document's path", |labels| {
        labels.contains("Work") && labels.contains("Notes") && labels.contains("Plan")
    });

    drop(server);
}

#[test]
fn a_new_document_scrolls_its_row_into_view() {
    shows("A document made at the foot of a long tree scrolls its row into the window.");

    let dir = temp_dir("open-new-scroll");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        for n in 1..=24 {
            http::folders::create(&base, &format!("Area {n:02}"), None)
                .await
                .expect("a filler folder");
        }
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    tree_eventually(&mut test, "the first row of the tree", |labels| {
        labels.contains("Area 01")
    });

    press_label(&mut test, text(Message::NewDocument).as_ref());

    when(&mut test, "the new document's row in view", |test| {
        support::row_of(test, "Untitled")
            .filter(|(_, y, _, h)| *y >= f64::from(TOPBAR) && y + h <= WINDOW_HEIGHT)
    });

    drop(server);
}
