use crate::support;

use std::time::Duration;

use crate::support::{
    Band, Server, answers, begin, drag, eventually_labels, runner, shows, temp_dir,
    tree_eventually, until,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::{FolderId, UserId};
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

fn published(dir: &std::path::Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

#[test]
fn a_folder_takes_a_place_among_folders() {
    shows("Two folders at the top level trade places, and both stay above the documents.");

    let dir = temp_dir("reorder-header");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        for name in ["First", "Second"] {
            let folder = http::folders::create(&base, name, None)
                .await
                .expect("a folder");

            http::documents::create(&base, &format!("{name} note"), Some(&folder.id))
                .await
                .expect("a document");
        }
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both folders", |labels| {
        labels.contains("First") && labels.contains("Second")
    });

    // The second folder takes the top, and the document stays below both folders.
    drag(&mut test, "Second", "First", Band::Top);

    until(&mut test, "the folder order", || {
        let folders = sync::runtime()
            .block_on(async { http::folders::list(&base).await })
            .ok()?;
        let mut roots: Vec<(f64, String)> = folders
            .iter()
            .filter(|one| one.parent_id.is_none())
            .map(|one| (one.position, one.name.clone()))
            .collect();

        roots.sort_by(|one, other| one.0.total_cmp(&other.0));

        (roots.into_iter().map(|(_, name)| name).collect::<Vec<_>>() == ["Second", "First"])
            .then_some(())
    });

    let labels = eventually_labels(&mut test, "the level", |labels| {
        labels.contains("Second") && labels.contains("First")
    });

    assert!(labels.find("Second") < labels.find("First"), "{labels}");

    drop(server);
}

#[test]
fn a_folder_moves_into_another_folder() {
    shows("A folder cannot take a place among documents, but it can move inside another folder.");

    let dir = temp_dir("reorder-folder-in");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (outer, inner) = sync::runtime().block_on(async {
        let outer = http::folders::create(&base, "Outer", None)
            .await
            .expect("the folder");
        let inner = http::folders::create(&base, "Inner", None)
            .await
            .expect("the second folder");

        http::documents::create(&base, "Note", None)
            .await
            .expect("the document");
        http::documents::create(&base, "Inside", Some(&outer.id))
            .await
            .expect("the inner document");

        (outer.id, inner.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "both folders", |labels| {
        labels.contains("Outer") && labels.contains("Inner")
    });

    // The target folder opens, so the branch that would take the row is in sight.
    support::click(&mut test, "Outer");
    eventually_labels(&mut test, "the branch", |labels| labels.contains("Inside"));
    support::settle(&mut test);

    // Let go over a document and the folder stays where it is.
    drag(&mut test, "Inner", "Note", Band::Middle);

    let kept = sync::runtime()
        .block_on(async { http::folders::list(&base).await })
        .expect("the folder list");

    assert_eq!(
        kept.iter()
            .find(|one| one.id == inner)
            .and_then(|one| one.parent_id.clone()),
        None
    );

    // Let go over a folder and it moves in.
    let start = support::point(&mut test, "Inner").expect("the carried folder");
    let landing = support::point(&mut test, "Outer").expect("the target folder");

    test.press_cursor(start);
    test.move_cursor(landing);
    support::settle(&mut test);
    test.release_cursor(landing);

    until(&mut test, "the folder inside Outer", || {
        let folders = sync::runtime()
            .block_on(async { http::folders::list(&base).await })
            .ok()?;

        folders
            .iter()
            .find(|one| one.id == inner)
            .filter(|one| one.parent_id.as_ref() == Some(&outer))
            .map(|_| ())
    });

    // The target is open, so the folder that moved is in sight under it.
    eventually_labels(&mut test, "the nested folder", |labels| {
        labels.contains("Inner")
    });

    drop(server);
}

#[test]
fn resting_on_a_closed_folder_opens_it() {
    shows("A carried document hesitates on a closed folder and the folder opens by itself.");

    let dir = temp_dir("reorder-dwell");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");

        http::documents::create(&base, "Inner", Some(&work.id))
            .await
            .expect("the child");
        http::documents::create(&base, "Loose", None)
            .await
            .expect("the document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    let labels = tree_eventually(&mut test, "the tree", |labels| {
        labels.contains("Work") && labels.contains("Loose")
    });

    // Closed: its child is out of sight.
    assert!(!labels.contains("Inner"), "{labels}");

    let start = support::point(&mut test, "Loose").expect("the carried row");
    let landing = support::point(&mut test, "Work").expect("the folder");

    test.press_cursor(start);
    test.move_cursor(landing);
    support::settle(&mut test);

    // Rest there long enough for the folder to open on its own.
    std::thread::sleep(Duration::from_millis(700));
    support::poll_some(&mut test);
    let labels = eventually_labels(&mut test, "the folder to open", |labels| {
        labels.contains("Inner")
    });

    assert!(labels.contains("Work"), "{labels}");

    test.release_cursor(landing);

    drop(server);
}

#[test]
fn a_document_moves_to_the_first_place_in_its_folder() {
    shows("A document already inside a folder takes the first place in it, above its siblings.");

    let dir = temp_dir("reorder-first-child");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let work: FolderId = sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");

        for title in ["Alpha", "Beta"] {
            http::documents::create(&base, title, Some(&work.id))
                .await
                .expect("a document");
        }

        work.id
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Work"));

    support::click(&mut test, "Work");
    eventually_labels(&mut test, "both children", |labels| {
        labels.contains("Alpha") && labels.contains("Beta")
    });

    // The foot of the folder row is the first place inside it.
    let start = support::point(&mut test, "Beta").expect("the second child");
    let landing = support::point(&mut test, "Work").expect("the folder row");

    let foot = landing.1 + f64::from(gaff::theme::ROW_HEIGHT) * 0.4;

    test.press_cursor(start);
    test.move_cursor((landing.0, foot));
    support::settle(&mut test);
    test.release_cursor((landing.0, foot));

    until(&mut test, "the first place", || {
        (order(&base, Some(&work)) == ["Beta", "Alpha"]).then_some(())
    });

    drop(server);
}

#[test]
fn a_document_never_lands_above_a_folder() {
    shows("Aim a document at the top of a folder and it goes inside, never above the folder.");

    let dir = temp_dir("reorder-no-above");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (work, note) = sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        let note = http::documents::create(&base, "Note", None)
            .await
            .expect("the document");

        (work.id, note.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the tree", |labels| {
        labels.contains("Work") && labels.contains("Note")
    });

    // The top edge of the folder row is the tempting spot: it must mean "inside".
    let start = support::point(&mut test, "Note").expect("the carried document");
    let landing = support::point(&mut test, "Work").expect("the folder row");

    test.press_cursor(start);
    test.move_cursor((landing.0, landing.1 - 14.));
    support::settle(&mut test);
    test.release_cursor((landing.0, landing.1 - 14.));

    until(&mut test, "the document inside the folder", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;

        stored
            .iter()
            .find(|one| one.id == note)
            .filter(|one| one.folder_id.as_ref() == Some(&work))
            .map(|_| ())
    });

    // Nothing sits at the root, so no document was placed above the folder.
    assert!(order(&base, None).is_empty());

    drop(server);
}

#[test]
fn a_document_aimed_at_a_nested_folder_goes_inside_it() {
    shows(
        "At any depth, the head of a folder row means the same as its middle: the document goes inside.",
    );

    let dir = temp_dir("reorder-no-above-deep");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let (work, inner) = sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");
        let inner = http::folders::create(&base, "Inner", Some(&work.id))
            .await
            .expect("the child folder");

        http::documents::create(&base, "Inner note", Some(&inner.id))
            .await
            .expect("a document");
        http::documents::create(&base, "Late", Some(&work.id))
            .await
            .expect("a document");

        (work.id, inner.id)
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Work"));

    support::click(&mut test, "Work");
    eventually_labels(&mut test, "the child folder", |labels| {
        labels.contains("Inner")
    });

    // Aim at the head of the child folder with a sibling document.
    let start = support::point(&mut test, "Late").expect("the carried document");
    let landing = support::point(&mut test, "Inner").expect("the child folder");

    test.press_cursor(start);
    test.move_cursor((landing.0, landing.1 - 14.));
    support::settle(&mut test);
    test.release_cursor((landing.0, landing.1 - 14.));

    until(&mut test, "the document inside the child folder", || {
        let stored = sync::runtime()
            .block_on(async { http::documents::list(&base).await })
            .ok()?;

        stored
            .iter()
            .find(|one| one.title == "Late")
            .filter(|one| one.folder_id.as_ref() == Some(&inner))
            .map(|_| ())
    });

    // Nothing moved to the parent level, so no line was offered above the child folder.
    assert!(order(&base, Some(&work)).is_empty());

    drop(server);
}

#[test]
fn two_documents_in_a_folder_trade_places_both_ways() {
    shows("Inside one folder, the second document moves above the first, and back below it.");

    let dir = temp_dir("reorder-inside-both");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let work: FolderId = sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");

        for title in ["One", "Two"] {
            http::documents::create(&base, title, Some(&work.id))
                .await
                .expect("a document");
        }

        work.id
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Work"));

    support::click(&mut test, "Work");
    eventually_labels(&mut test, "both documents", |labels| {
        labels.contains("One") && labels.contains("Two")
    });

    // Up: the second document takes the top of its folder.
    let two = support::point(&mut test, "Two").expect("the second document");
    let one = support::point(&mut test, "One").expect("the first document");

    test.press_cursor(two);
    test.move_cursor((one.0, one.1 - 12.));
    support::settle(&mut test);
    test.release_cursor((one.0, one.1 - 12.));

    until(&mut test, "the second document first", || {
        (order(&base, Some(&work)) == ["Two", "One"]).then_some(())
    });

    let labels = eventually_labels(&mut test, "the new order", |labels| {
        labels.contains("Two") && labels.contains("One")
    });

    assert!(labels.find("Two") < labels.find("One"), "{labels}");

    // Down: it goes back under the other one.
    // A row that just landed is still sliding; a person waits for it before aiming again.
    std::thread::sleep(Duration::from_millis(240));
    support::settle(&mut test);

    let two = support::point(&mut test, "Two").expect("the second document");
    let one = support::point(&mut test, "One").expect("the first document");

    let under = one.1 + f64::from(gaff::theme::ROW_HEIGHT) / 3.;

    test.press_cursor(two);
    test.move_cursor((one.0, under));
    support::settle(&mut test);
    test.release_cursor((one.0, under));

    until(&mut test, "the second document last", || {
        (order(&base, Some(&work)) == ["One", "Two"]).then_some(())
    });

    let labels = eventually_labels(&mut test, "the level back in order", |labels| {
        labels.contains("Two") && labels.contains("One")
    });

    assert!(labels.find("One") < labels.find("Two"), "{labels}");

    drop(server);
}

#[test]
fn a_child_folder_does_not_block_the_first_place() {
    shows(
        "With a folder among the documents, the last document still reaches the top of that level.",
    );

    let dir = temp_dir("reorder-mixed-level");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let work: FolderId = sync::runtime().block_on(async {
        let work = http::folders::create(&base, "Work", None)
            .await
            .expect("the folder");

        // The folder is made between the two documents, so its position sits between theirs.
        http::documents::create(&base, "Alpha", Some(&work.id))
            .await
            .expect("a document");
        http::folders::create(&base, "Inner", Some(&work.id))
            .await
            .expect("a child folder");
        http::documents::create(&base, "Beta", Some(&work.id))
            .await
            .expect("a document");

        work.id
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Work"));

    support::click(&mut test, "Work");
    eventually_labels(&mut test, "the level", |labels| {
        labels.contains("Alpha") && labels.contains("Beta") && labels.contains("Inner")
    });

    let start = support::point(&mut test, "Beta").expect("the last document");
    let landing = support::point(&mut test, "Alpha").expect("the first document");

    test.press_cursor(start);
    test.move_cursor((landing.0, landing.1 - 12.));
    support::settle(&mut test);
    test.release_cursor((landing.0, landing.1 - 12.));

    until(&mut test, "the last document first", || {
        (order(&base, Some(&work)) == ["Beta", "Alpha"]).then_some(())
    });

    drop(server);
}
