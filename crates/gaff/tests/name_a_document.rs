mod support;

use freya::prelude::{Key, NamedKey};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use support::{
    Server, answers, begin, click, eventually, eventually_labels, point, runner, settle, shot,
    shows, temp_dir,
};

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

    shot(&mut test);
    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    click(&mut test, text(Message::NewDocument).as_ref());
    eventually(&mut test, "the new row", |screen| {
        screen.contains("Untitled")
    });
    settle(&mut test);
    shot(&mut test);

    test.write_text("Notes");
    test.press_key(Key::Named(NamedKey::Enter));
    shot(&mut test);

    eventually_labels(&mut test, "the typed name in the tree", |labels| {
        labels.contains("Notes")
    });

    // The body opens with the name it was just given.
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
    shot(&mut test);

    drop(server);
}

#[test]
fn double_clicking_a_row_renames_it_in_place() {
    shows("Two clicks on a row open its name, and Enter keeps the new one.");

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

    shot(&mut test);
    eventually(&mut test, "the row in the tree", |screen| {
        screen.contains("Plan")
    });

    let at = point(&mut test, "Plan").expect("the document row");
    test.click_cursor(at);
    test.click_cursor(at);
    shot(&mut test);

    eventually(&mut test, "the row open for typing", |screen| {
        screen.contains("Plan")
    });

    test.write_text("Roadmap");
    test.press_key(Key::Named(NamedKey::Enter));
    shot(&mut test);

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
    shot(&mut test);

    drop(server);
}
