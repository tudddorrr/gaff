use crate::support;

use crate::support::{
    Server, answers, begin, eventually, eventually_labels, runner, settle, shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::sync;
use gaff::text::{Message, text};

// The title the server writes into a device with no documents, named in
// server/src/db/starter-document.ts.
const WELCOME: &str = "Welcome to Gaff";

#[test]
fn a_first_launch_with_no_data_says_so() {
    shows("A fresh app has nothing to open, and says so without a terminal.");
    let mut test = runner(begin(None, None, &temp_dir("discovery-offline")));

    let seen = support::texts(&mut test).join("\n");

    assert!(
        seen.contains(text(Message::NotAvailable).as_ref()),
        "{seen}"
    );
}

#[test]
fn the_app_finds_a_running_server_without_configuration() {
    shows(
        "A server starts, publishes its port, and the app opens the tour a device with no documents comes with, without a word of configuration.",
    );

    let dir = temp_dir("discovery-online");
    let server = Server::spawn_as_is(&dir);

    sync::runtime().block_on(answers(&dir));

    let published = discovery::resolve(None, &dir).expect("the server published itself");
    let start = begin(
        Some(&published.http),
        published.user.as_ref().map(|user| user.as_str()),
        &dir,
    );
    let mut test = runner(start);

    // The tree lands with the document the device has never held before, so the row proves the
    // server answered.
    let seen = eventually_labels(&mut test, "the document on the device", |labels| {
        labels.contains(WELCOME)
    });

    assert!(!seen.contains(text(Message::EmptyList).as_ref()), "{seen}");
    assert!(
        !seen.contains(text(Message::NotAvailable).as_ref()),
        "{seen}"
    );

    // The row lands in the tree, and the window draws it on the next frame.
    settle(&mut test);

    drop(server);
}

#[test]
fn an_empty_workspace_says_nothing_about_a_room() {
    shows("An empty workspace has no room to report on, so the tree's foot stays quiet.");

    let dir = temp_dir("no-room");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let published = discovery::resolve(None, &dir).expect("the server published itself");
    let start = begin(
        Some(&published.http),
        published.user.as_ref().map(|user| user.as_str()),
        &dir,
    );
    let mut test = runner(start);

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });
    settle(&mut test);

    let seen = support::screen(&mut test);

    assert!(
        !seen.contains(text(Message::Reconnecting).as_ref()),
        "a window with no document claims a room: {seen}"
    );

    drop(server);
}

#[test]
fn a_room_that_drops_says_it_is_reconnecting() {
    shows("The server stops, and the pane says it is reconnecting while the app reaches for it.");

    let dir = temp_dir("room-drops");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    // No fixed URL: the client reads server.url on every attempt, so a new port is picked up.
    let published = discovery::resolve(None, &dir).expect("the server published itself");
    let start = begin(
        None,
        published.user.as_ref().map(|user| user.as_str()),
        &dir,
    );
    let base = published.http.clone();

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(start);

    support::eventually_labels(&mut test, "the document in the tree", |labels| {
        labels.contains("Plan")
    });

    // The socket opens on its own, and no line claims otherwise once it has.
    let linking = eventually(&mut test, "the room to open", |screen| {
        !screen.contains(text(Message::Reconnecting).as_ref())
    });
    assert!(
        !linking.contains(text(Message::Reconnecting).as_ref()),
        "{linking}"
    );

    drop(server);

    let gone = eventually(&mut test, "the room to drop", |screen| {
        screen.contains(text(Message::Reconnecting).as_ref())
    });
    assert!(
        gone.contains(text(Message::Reconnecting).as_ref()),
        "{gone}"
    );

    // A server that comes back clears the line without a restart.
    let again = Server::spawn_as_is(&dir);

    sync::runtime().block_on(answers(&dir));

    let back = eventually(&mut test, "the room to come back", |screen| {
        !screen.contains(text(Message::Reconnecting).as_ref())
    });
    assert!(
        !back.contains(text(Message::Reconnecting).as_ref()),
        "{back}"
    );

    drop(again);
}
