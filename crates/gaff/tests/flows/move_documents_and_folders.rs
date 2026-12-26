use crate::support;

use std::time::Duration;

use crate::support::{
    Band, Server, begin, drag, eventually_labels, order, published, runner, shows, temp_dir,
    tree_eventually, until,
};
use gaff::http;
use gaff::ids::FolderId;
use gaff::sync;

#[test]
fn a_folder_takes_a_place_among_folders() {
    shows("Two folders at the top level trade places, and both stay above the documents.");

    let dir = temp_dir("reorder-header");
    let server = Server::spawn(&dir);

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

        // A root document stands under both folders, so the order can prove they stay above it.
        http::documents::create(&base, "Loose", None)
            .await
            .expect("a root document");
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

    let labels = eventually_labels(&mut test, "the new order in the tree", |labels| {
        labels.contains("Second")
            && labels.contains("First")
            && labels.contains("Loose")
            && labels
                .find("Second")
                .zip(labels.find("First"))
                .is_some_and(|(second, first)| second < first)
            && labels
                .find("First")
                .zip(labels.find("Loose"))
                .is_some_and(|(first, loose)| first < loose)
    });

    assert!(labels.find("Second") < labels.find("First"), "{labels}");
    assert!(labels.find("First") < labels.find("Loose"), "{labels}");

    drop(server);
}

#[test]
fn a_folder_moves_into_another_folder() {
    shows("A folder cannot take a place among documents, but it can move inside another folder.");

    let dir = temp_dir("reorder-folder-in");
    let server = Server::spawn(&dir);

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
    if !support::tree_shows(&mut test, "Inside") {
        support::click(&mut test, "Outer");
    }
    eventually_labels(&mut test, "the branch", |labels| labels.contains("Inside"));
    support::settle(&mut test);

    // Let go over a document and the folder stays where it is.
    drag(&mut test, "Inner", "Note", Band::Middle);
    support::poll_some(&mut test);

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
    drag(&mut test, "Inner", "Outer", Band::Middle);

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

    tree_eventually(&mut test, "the tree", |labels| {
        labels.contains("Work") && labels.contains("Loose")
    });

    // The window may open this folder for the document inside it, so close it before the carry.
    if support::tree_shows(&mut test, "Inner") {
        support::click(&mut test, "Work");
        tree_eventually(&mut test, "the closed folder", |labels| {
            labels.contains("Work") && !labels.contains("Inner")
        });
    }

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

    if !support::tree_shows(&mut test, "Alpha") {
        support::click(&mut test, "Work");
    }
    eventually_labels(&mut test, "both children", |labels| {
        labels.contains("Alpha") && labels.contains("Beta")
    });

    // The foot of the folder row is the first place inside it.
    drag(&mut test, "Beta", "Work", Band::Bottom);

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
    drag(&mut test, "Note", "Work", Band::Top);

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

    tree_eventually(&mut test, "the folder and its children", |labels| {
        labels.contains("Work") && labels.contains("Inner") && labels.contains("Late")
    });

    // Aim at the head of the child folder with a sibling document.
    drag(&mut test, "Late", "Inner", Band::Top);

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

    tree_eventually(&mut test, "both documents", |labels| {
        labels.contains("Work") && labels.contains("One") && labels.contains("Two")
    });

    // Up: the second document takes the top of its folder.
    drag(&mut test, "Two", "One", Band::Top);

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

    drag(&mut test, "Two", "One", Band::Bottom);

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

    tree_eventually(&mut test, "the level", |labels| {
        labels.contains("Work")
            && labels.contains("Alpha")
            && labels.contains("Beta")
            && labels.contains("Inner")
    });

    drag(&mut test, "Beta", "Alpha", Band::Top);

    until(&mut test, "the last document first", || {
        (order(&base, Some(&work)) == ["Beta", "Alpha"]).then_some(())
    });

    drop(server);
}
