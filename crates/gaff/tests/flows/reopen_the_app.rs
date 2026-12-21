use crate::support;

use crate::support::{
    Server, begin, click, eventually_labels, press_label, published, runner, shows, temp_dir, until,
};
use gaff::http;
use gaff::ids::FolderId;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn the_tree_comes_back_open_and_selected() {
    shows("Open a folder, come back to the app, and the folder is still open and still selected.");

    let dir = temp_dir("same-view");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);

    let work: FolderId = sync::runtime().block_on(async {
        let folder = http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");

        http::documents::create(&base, "Plan", Some(&folder.id))
            .await
            .expect("a new document");

        folder.id
    });

    let mut first = runner(start.clone());

    eventually_labels(&mut first, "the closed folder", |labels| {
        labels.contains("Work")
    });

    // A press on the folder opens it and selects it.
    click(&mut first, "Work");
    eventually_labels(&mut first, "the document under the open folder", |labels| {
        labels.contains("Plan")
    });

    drop(first);

    let mut again = runner(start);

    // The document sits under its folder, so its row only shows while that folder is open.
    let labels = eventually_labels(&mut again, "the tree after a restart", |labels| {
        labels.contains("Plan")
    });
    assert!(labels.contains("Work"), "{labels}");
    assert!(
        support::row_of(&mut again, "Plan").is_some(),
        "the document row did not come back under its folder"
    );

    // A maker works under the selected row, so the new folder names what came back selected.
    press_label(&mut again, text(Message::NewFolder).as_ref());
    support::keyboard_on(&mut again, "rename", "the folder name field");
    again.write_text("Ideas");
    again.press_key(Key::Enter);

    until(
        &mut again,
        "the folder made under the selected folder",
        || {
            let folders = sync::runtime()
                .block_on(async { http::folders::list(&base).await })
                .ok()?;

            folders
                .iter()
                .find(|one| one.name == "Ideas")
                .filter(|one| one.parent_id.as_ref() == Some(&work))
                .map(|_| ())
        },
    );

    drop(server);
}
