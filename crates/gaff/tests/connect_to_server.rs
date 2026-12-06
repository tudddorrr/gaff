mod support;

use gaff::discovery;
use gaff::sync;
use gaff::text::{Message, text};
use support::{Server, answers, begin, eventually, runner, shot, shows, temp_dir};

#[test]
fn a_first_launch_with_no_data_says_so() {
    shows("A fresh app has nothing to open, and says so without a terminal.");
    let mut test = runner(begin(None, None, &temp_dir("discovery-offline")));

    shot(&mut test);
    let seen = support::texts(&mut test).join("\n");
    shot(&mut test);

    assert!(
        seen.contains(text(Message::NotAvailable).as_ref()),
        "{seen}"
    );
}

#[test]
fn the_app_finds_a_running_server_without_configuration() {
    shows(
        "A server starts, publishes its port, and the app opens its empty workspace without a word of configuration.",
    );

    let dir = temp_dir("discovery-online");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let published = discovery::resolve(None, &dir).expect("the server published itself");
    let start = begin(
        Some(&published.http),
        published.user.as_ref().map(|user| user.as_str()),
        &dir,
    );
    let mut test = runner(start);

    shot(&mut test);
    let seen = eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    assert!(
        !seen.contains(text(Message::NotAvailable).as_ref()),
        "{seen}"
    );
    shot(&mut test);

    drop(server);
}
