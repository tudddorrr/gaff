use crate::support;

// What a failure says, and where it says it: the surface the person was using.
use std::path::Path;
use std::time::{Duration, Instant};

use crate::support::{
    Server, Window, answers, begin, click, eventually, press_chord, press_label, runner, shows,
    temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::keys::Action;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

fn published(dir: &Path) -> (String, UserId) {
    let server = discovery::resolve(None, dir).expect("the server published itself");

    (
        server.http.clone(),
        server.user.clone().expect("a published user"),
    )
}

// Waits until the callout keyed `key` shows, then answers the words on screen.
fn shown(test: &mut Window, key: &str, what: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(15);

    loop {
        if test.inner.find(key).is_some() {
            return support::screen(test);
        }

        if Instant::now() > deadline {
            panic!(
                "{what} never showed. The screen reads:\n{}",
                support::screen(test)
            );
        }

        test.poll_n(Duration::from_millis(20), 5);
    }
}

#[test]
fn the_tree_says_a_row_is_gone_and_retry_takes_the_line_away() {
    shows(
        "A row the server no longer holds answers a rename with a line above the tree, and Retry clears it.",
    );

    let dir = temp_dir("alerts-tree");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let document = sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document")
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    support::eventually_labels(&mut test, "the row in the tree", |labels| {
        labels.contains("Plan")
    });

    // The document goes behind the window's back, so the row is stale.
    sync::runtime().block_on(async {
        http::documents::delete(&base, &document.id)
            .await
            .expect("the delete")
    });

    click(&mut test, "Plan");
    press_chord(&mut test, Action::Rename);
    support::keyboard(&mut test, "the name field");
    test.write_text("Renamed");
    test.press_key(Key::Enter);

    let seen = shown(&mut test, "notice", "the toast");
    assert!(
        seen.contains(text(Message::NoDocument).as_ref()),
        "the line does not say the row is gone:\n{seen}"
    );

    press_label(&mut test, text(Message::Retry).as_ref());

    eventually(&mut test, "the line to go", |screen| {
        !screen.contains(text(Message::NoDocument).as_ref())
    });

    drop(server);
}

#[test]
fn the_chat_says_the_agent_is_not_set_up_where_the_person_asked() {
    shows(
        "An ask with no agent set up answers in the chat itself, over the field the person used.",
    );

    let dir = temp_dir("alerts-chat");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document")
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the chat card", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
    });

    // With no agent set up, the card says so and the field stands down: there is nothing to type.
    let offered = eventually(&mut test, "the card's no-agent block", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
            && screen.contains(text(Message::NoAgentText).as_ref())
    });
    assert!(
        support::point_by_label(&mut test, text(Message::AskPlaceholder).as_ref()).is_none(),
        "the field still offers to send: {offered}"
    );

    // The link takes the person to the page that holds the subscription, the model and the key,
    // rather than refusing after a send.
    press_label(&mut test, text(Message::SetUpAgent).as_ref());

    eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::NoAgentsYet).as_ref())
            && screen.contains(text(Message::AddAgent).as_ref())
    });

    drop(server);
}

#[test]
fn the_form_says_what_a_new_agent_still_needs_above_save() {
    shows("Saving an agent with no name shows the line under the name box, above Save.");

    let dir = temp_dir("alerts-form");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    press_label(&mut test, text(Message::Settings).as_ref());
    eventually(&mut test, "the agent page", |screen| {
        screen.contains(text(Message::NoAgentsYet).as_ref())
    });

    press_label(&mut test, text(Message::AddAgent).as_ref());

    eventually(&mut test, "the one subscription in the menu", |screen| {
        screen.contains("OpenCode Go")
    });

    press_label(&mut test, "OpenCode Go");

    eventually(&mut test, "the agent form", |screen| {
        screen.contains(text(Message::ApiKey).as_ref())
    });

    press_label(&mut test, text(Message::Save).as_ref());

    let seen = eventually(&mut test, "the words under the name", |screen| {
        screen.contains(text(Message::Required).as_ref())
    });
    assert!(seen.contains(text(Message::Required).as_ref()), "{seen}");

    // The line stands under a box and nowhere else: it is a child of that field's group.
    let in_field = test
        .inner
        .elements()
        .into_iter()
        .any(|info| info.key.as_deref() == Some("field-error"));
    assert!(in_field, "the words do not stand under a field");

    // The line fades in, so the flow lets it arrive before the recording takes its last frame.
    support::poll_some(&mut test);
    support::poll_some(&mut test);

    drop(server);
}
