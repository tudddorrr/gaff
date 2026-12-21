use crate::support;

use std::time::Duration;

use crate::support::{
    Band, Server, answers, begin, drag, eventually_labels, runner, shows, temp_dir,
    tree_eventually, until,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::{DocumentId, FolderId, UserId};
use gaff::sync;

// The stored order of one level, by title.
fn order(base: &str, parent: Option<&FolderId>) -> Vec<String> {
    let base = base.to_string();
    let stored = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    let mut rows: Vec<(f64, String)> = stored
        .iter()
        .filter(|one| one.folder_id.as_ref() == parent)
        .map(|one| (one.position, one.title.clone()))
        .collect();

    rows.sort_by(|one, other| one.0.total_cmp(&other.0));

    rows.into_iter().map(|(_, title)| title).collect()
}

fn settled(test: &mut support::Window, base: &str, parent: Option<&FolderId>, want: &[&str]) {
    let want: Vec<String> = want.iter().map(|title| title.to_string()).collect();

    until(test, &format!("the order {want:?}"), || {
        (order(base, parent) == want).then_some(())
    });
}

fn published(dir: &std::path::Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

#[test]
fn dragging_a_document_above_another_reorders_the_tree() {
    shows("Drag one document onto the line above another, and the tree keeps the new order.");

    let dir = temp_dir("reorder-drag");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (first, second) = sync::runtime().block_on(async {
        let alpha = http::documents::create(&base, "Alpha", None)
            .await
            .expect("the first document");
        let beta = http::documents::create(&base, "Beta", None)
            .await
            .expect("the second document");

        (alpha.id, beta.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both documents", |labels| {
        labels.contains("Alpha") && labels.contains("Beta")
    });

    let start = support::point(&mut test, "Beta").expect("the second row");
    let landing = support::point(&mut test, "Alpha").expect("the first row");

    test.press_cursor(start);
    test.move_cursor((landing.0, landing.1 - 9.));
    support::settle(&mut test);
    test.release_cursor((landing.0, landing.1 - 9.));

    let listed = eventually_labels(&mut test, "the new order", |labels| {
        match (labels.find("Beta"), labels.find("Alpha")) {
            (Some(beta), Some(alpha)) => beta < alpha,
            _ => false,
        }
    });
    assert!(listed.contains("Alpha"), "{listed}");

    until(&mut test, "the stored order", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;
        let at = |id: &DocumentId| {
            stored
                .iter()
                .find(|one| &one.id == id)
                .map(|one| one.position)
        };

        (at(&second)? < at(&first)?).then_some(())
    });

    let stored = sync::runtime()
        .block_on(async { http::documents::list(&base).await })
        .expect("the document list");
    let at = |id: &DocumentId| {
        stored
            .iter()
            .find(|one| &one.id == id)
            .map(|one| one.position)
            .unwrap_or_default()
    };

    // The list route answers by title, so the order lives in the positions.
    assert!(at(&second) < at(&first));

    drop(server);
}

#[test]
fn dragging_below_the_last_row_puts_a_document_at_the_end() {
    shows("Drag a row into the empty room under the list and it lands last.");

    let dir = temp_dir("reorder-tail");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (first, second) = sync::runtime().block_on(async {
        let alpha = http::documents::create(&base, "Alpha", None)
            .await
            .expect("the first document");
        let beta = http::documents::create(&base, "Beta", None)
            .await
            .expect("the second document");

        (alpha.id, beta.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both documents", |labels| {
        labels.contains("Alpha") && labels.contains("Beta")
    });

    let start = support::point(&mut test, "Alpha").expect("the first row");
    let tail = support::point(&mut test, "Beta").expect("the last row");

    test.press_cursor(start);
    test.move_cursor((tail.0, tail.1 + 20.));
    support::settle(&mut test);
    test.release_cursor((tail.0, tail.1 + 20.));

    until(&mut test, "the stored order", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;
        let at = |id: &DocumentId| {
            stored
                .iter()
                .find(|one| &one.id == id)
                .map(|one| one.position)
        };

        (at(&first)? > at(&second)?).then_some(())
    });

    drop(server);
}

#[test]
fn dragging_a_document_onto_a_folder_puts_it_inside() {
    shows("Drag a document onto a folder and it moves in, one gesture, no menu.");

    let dir = temp_dir("reorder-inside");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (folder, document): (FolderId, DocumentId) = sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        let plan = http::documents::create(&base, "Plan", None)
            .await
            .expect("the document");

        (work.id, plan.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the tree", |labels| {
        labels.contains("Work") && labels.contains("Plan")
    });

    let start = support::point(&mut test, "Plan").expect("the document row");
    let landing = support::point(&mut test, "Work").expect("the folder row");

    test.press_cursor(start);
    test.move_cursor(landing);
    support::settle(&mut test);
    test.release_cursor(landing);

    until(&mut test, "the document inside the folder", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;

        stored
            .iter()
            .find(|one| one.id == document)
            .filter(|one| one.folder_id.as_ref() == Some(&folder))
            .map(|_| ())
    });

    // The closed folder keeps its name, its state and its child out of sight.
    let labels = tree_eventually(&mut test, "the child to leave the root", |labels| {
        !labels.contains("Plan")
    });
    assert!(labels.contains("Work"), "{labels}");

    drop(server);
}

#[test]
fn a_press_that_does_not_travel_opens_the_document() {
    shows("A press and release on a row opens it; only a travelled press carries it.");

    let dir = temp_dir("reorder-click");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Alpha", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the row", |labels| labels.contains("Alpha"));

    let at = support::point(&mut test, "Alpha").expect("the row");
    test.press_cursor(at);
    test.move_cursor(at);
    test.release_cursor(at);

    // The pane holds the document, and its file is the one row in the tree.
    let labels = tree_eventually(&mut test, "no rename, no move", |labels| {
        labels.contains("Alpha")
    });

    assert!(!labels.contains("Untitled"), "{labels}");
    assert_eq!(order(&base, None), ["Alpha"]);

    drop(server);
}

#[test]
fn a_row_dropped_on_itself_changes_nothing() {
    shows("Carrying a row over its own body and letting go leaves the list alone.");

    let dir = temp_dir("reorder-self");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Alpha", None)
            .await
            .expect("a document");
        http::documents::create(&base, "Beta", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both rows", |labels| {
        labels.contains("Alpha") && labels.contains("Beta")
    });

    let start = support::point(&mut test, "Beta").expect("the row");
    test.press_cursor(start);
    test.move_cursor((start.0, start.1 + 4.));
    test.release_cursor((start.0, start.1 + 4.));

    settled(&mut test, &base, None, &["Alpha", "Beta"]);

    drop(server);
}

#[test]
fn a_document_dropped_on_a_closed_folder_lands_inside_it() {
    shows("A closed folder still takes a document dropped on it, and keeps its own state.");

    let dir = temp_dir("reorder-closed");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (work, _) = sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        http::documents::create(&base, "Plan", None)
            .await
            .expect("the document");

        (folder.id, ())
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the tree", |labels| {
        labels.contains("Work") && labels.contains("Plan")
    });

    drag(&mut test, "Plan", "Work", Band::Middle);

    until(&mut test, "the document inside the closed folder", || {
        (order(&base, Some(&work)) == ["Plan"]).then_some(())
    });

    // The folder stayed closed, so its child is out of sight.
    // The tree takes the drop at once, so the child leaves the root without waiting on the request.
    let labels = tree_eventually(&mut test, "the child to leave the root", |labels| {
        !labels.contains("Plan")
    });
    assert!(labels.contains("Work"), "{labels}");

    drop(server);
}

#[test]
fn dropping_above_a_folder_lifts_a_document_to_the_root() {
    shows(
        "Carrying a document out of a folder onto the line above the folder puts it back at the root.",
    );

    let dir = temp_dir("reorder-lift");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (work, _) = sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("the document");

        (folder.id, ())
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Work"));

    support::click(&mut test, "Work");
    eventually_labels(&mut test, "the child", |labels| labels.contains("Plan"));

    // The head of the tree has no words of its own: it is the icon row above the first one.
    let head = (
        gaff::theme::SIDEBAR as f64 / 2.,
        f64::from(gaff::theme::TOPBAR + gaff::theme::space::SM + gaff::theme::BAR_HEIGHT / 2.0),
    );

    support::drag_to(&mut test, "Plan", head);

    settled(&mut test, &base, None, &["Plan"]);
    assert!(order(&base, Some(&work)).is_empty());

    drop(server);
}

#[test]
fn the_last_row_drags_to_the_top() {
    shows("The last row goes to the top of the list in one carry.");

    let dir = temp_dir("reorder-last-first");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        for title in ["Alpha", "Beta", "Gamma"] {
            http::documents::create(&base, title, None)
                .await
                .expect("a document");
        }
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "three rows", |labels| labels.contains("Gamma"));

    drag(&mut test, "Gamma", "Alpha", Band::Top);

    settled(&mut test, &base, None, &["Gamma", "Alpha", "Beta"]);

    drop(server);
}

#[test]
fn a_drag_out_of_the_tree_changes_nothing() {
    shows("Letting go over the page instead of the tree leaves the list as it was.");

    let dir = temp_dir("reorder-away");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Alpha", None)
            .await
            .expect("a document");
        http::documents::create(&base, "Beta", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both rows", |labels| {
        labels.contains("Alpha") && labels.contains("Beta")
    });

    let start = support::point(&mut test, "Beta").expect("the row");
    test.press_cursor(start);
    test.move_cursor((700., 400.));
    test.release_cursor((700., 400.));

    settled(&mut test, &base, None, &["Alpha", "Beta"]);

    drop(server);
}

#[test]
fn two_drags_in_a_row_both_land() {
    shows("A second carry works straight after the first, with no state left over.");

    let dir = temp_dir("reorder-twice");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        for title in ["Alpha", "Beta", "Gamma"] {
            http::documents::create(&base, title, None)
                .await
                .expect("a document");
        }
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "three rows", |labels| labels.contains("Gamma"));

    drag(&mut test, "Beta", "Alpha", Band::Top);
    settled(&mut test, &base, None, &["Beta", "Alpha", "Gamma"]);

    // A row in flight paints past its slot for a moment; a person waits and aims again.
    std::thread::sleep(Duration::from_millis(240));
    support::settle(&mut test);

    drag(&mut test, "Gamma", "Beta", Band::Top);

    settled(&mut test, &base, None, &["Gamma", "Beta", "Alpha"]);

    drop(server);
}
