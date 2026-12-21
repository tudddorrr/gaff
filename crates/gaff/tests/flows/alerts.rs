use crate::support;

use crate::support::{
    Server, begin, click, eventually, eventually_key, press_chord, press_label, published, runner,
    shows, temp_dir,
};
use gaff::http;
use gaff::keys::Action;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn the_tree_says_a_row_is_gone_and_retry_takes_the_line_away() {
    shows(
        "A row the server no longer holds answers a rename with a line above the tree, and Retry clears it.",
    );

    let dir = temp_dir("alerts-tree");
    let server = Server::spawn(&dir);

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
    support::keyboard_on(&mut test, "rename", "the name field");
    test.write_text("Renamed");
    test.press_key(Key::Enter);

    let seen = eventually_key(&mut test, "notice", "the toast");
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
fn the_chat_with_no_agent_points_to_the_agent_page() {
    shows(
        "With no agent set up, the chat says so instead of offering a field, and its link opens the agent page.",
    );

    let dir = temp_dir("alerts-chat");
    let server = Server::spawn(&dir);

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

    eventually(&mut test, "the words under the name", |screen| {
        screen.contains(text(Message::Required).as_ref())
    });

    // The line stands under the name field and inside its column.
    let required =
        support::box_of(&mut test, text(Message::Required).as_ref()).expect("the required line");
    let field =
        support::field_box(&mut test, text(Message::Name).as_ref()).expect("the name field");

    assert!(
        required.1 > field.1 && required.1 < field.1 + 80.0,
        "the required line stands at {} over the field at {}",
        required.1,
        field.1
    );
    assert!(
        required.0 >= field.0 - 16.0 && required.0 <= field.0 + field.2,
        "the required line stands at {} across a field from {} to {}",
        required.0,
        field.0,
        field.0 + field.2
    );

    // The line fades in, so the flow lets it arrive before the recording takes its last frame.
    support::poll_some(&mut test);
    support::poll_some(&mut test);

    drop(server);
}
