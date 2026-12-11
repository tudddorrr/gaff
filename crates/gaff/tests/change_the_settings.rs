mod support;

use std::path::Path;

use freya::prelude::{Key, NamedKey};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::sync;
use gaff::text::{Message, text};
use support::{
    Server, answers, begin, box_of, click, eventually, eventually_labels, point_by_label,
    press_label, runner, settle, shows, temp_dir, tree_eventually,
};

fn published(dir: &Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

// The gear lives in the sidebar header, and the screen it opens holds the whole window.
fn gear(test: &mut support::Window) {
    let at = point_by_label(test, text(Message::Settings).as_ref()).expect("the settings button");

    test.click_cursor(at);
    settle(test);
}

#[test]
fn the_gear_opens_a_screen_with_a_rail_of_pages() {
    shows(
        "The gear opens the settings screen, on the agent page, and Escape puts the window back.",
    );

    let dir = temp_dir("settings-screen");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    gear(&mut test);

    // The rail names both pages, and the body holds the agent form.
    eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::Agents).as_ref())
            && screen.contains(text(Message::Appearance).as_ref())
            && screen.contains(text(Message::Model).as_ref())
            && screen.contains(text(Message::ApiKey).as_ref())
            && screen.contains(text(Message::KeyOnDevice).as_ref())
    });

    // A press on the rail's other page moves the body to it.
    click(&mut test, text(Message::Appearance).as_ref());

    eventually(&mut test, "the appearance page", |screen| {
        screen.contains(text(Message::OpensOn).as_ref())
            && screen.contains(text(Message::Editor).as_ref())
    });

    test.press_key(Key::Named(NamedKey::Escape));

    eventually(&mut test, "the workspace again", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
            && !screen.contains(text(Message::OpensOn).as_ref())
    });

    drop(server);
}

#[test]
fn the_settings_rail_keeps_the_window_s_one_size_and_one_line() {
    shows(
        "The document name, the chat title and the settings rail share one size and one top edge.",
    );

    let dir = temp_dir("settings-measure");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);

    sync::runtime().block_on(async {
        let archive = http::folders::create(&base, "Archive", None)
            .await
            .expect("the folder");

        http::documents::create(&base, "Plan", Some(&archive.id))
            .await
            .expect("the document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually_labels(&mut test, "the folder", |labels| labels.contains("Archive"));

    let folder = box_of(&mut test, "Archive").expect("the folder row");

    click(&mut test, "Archive");
    eventually_labels(&mut test, "the document inside it", |labels| {
        labels.contains("Plan")
    });
    click(&mut test, "Plan");

    // The closed tree leaves the document's name in the bar alone, so the measurement names it.
    press_label(&mut test, text(Message::CollapseAll).as_ref());
    tree_eventually(&mut test, "the closed tree", |labels| {
        !labels.contains("Plan")
    });

    let name = box_of(&mut test, "Plan").expect("the document name in the bar");
    let chat = box_of(&mut test, "Chat").expect("the chat title");

    gear(&mut test);

    let rail_title = box_of(&mut test, "Settings").expect("the rail title");
    let rail_row = box_of(&mut test, "Agents").expect("the first rail row");

    // A title takes one size and one top edge wherever it stands.
    assert_eq!(
        name.2, chat.2,
        "the name and the chat title differ in height"
    );
    assert_eq!(chat.2, rail_title.2, "the chat and setting titles differ");
    assert!(
        (name.1 - chat.1).abs() <= 1.,
        "the name stands at {} and the chat title at {}",
        name.1,
        chat.1
    );
    assert!(
        (chat.1 - rail_title.1).abs() <= 1.,
        "the chat title stands at {} and the settings title at {}",
        chat.1,
        rail_title.1
    );

    // A page row in the rail takes the tree's row: one size, one left edge.
    assert_eq!(
        folder.2, rail_row.2,
        "a rail row and a tree row differ in height"
    );
    assert!(
        (folder.0 - rail_row.0).abs() <= 1.,
        "a tree row starts at {} and a rail row at {}",
        folder.0,
        rail_row.0
    );

    drop(server);
}

#[test]
fn the_window_opens_on_the_view_a_person_chose() {
    shows("A person picks the editor in settings, and the next launch brings the field back.");

    let dir = temp_dir("settings-view");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut first = runner(start.clone());

    eventually(&mut first, "the document in the bar", |screen| {
        screen.contains("Plan")
    });

    // Write the mark through the editor, so the two views can be told apart by eye.
    press_label(&mut first, text(Message::Editor).as_ref());
    settle(&mut first);
    first.write_text("# Ship it");

    eventually(&mut first, "the typed text", |screen| {
        screen.contains("# Ship it")
    });

    // Choose the editor as the view the window opens on.
    gear(&mut first);
    click(&mut first, text(Message::Appearance).as_ref());

    eventually(&mut first, "the appearance page", |screen| {
        screen.contains(text(Message::OpensOn).as_ref())
    });

    click(&mut first, text(Message::Editor).as_ref());

    drop(first);

    let mut again = runner(start);

    // The preview renders the mark away, so the mark on screen is the field itself.
    eventually(&mut again, "the field after a reopen", |screen| {
        screen.contains("# Ship it")
    });

    drop(server);
}
