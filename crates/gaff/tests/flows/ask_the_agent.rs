use std::path::Path;
use std::time::Duration;

use crate::support::{
    self, Server, Stub, begin, box_of, click, eventually, press_label, published, runner, screen,
    set_up_agent, settle, shows, temp_dir,
};
use gaff::http;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

// The name a document holds until a person gives it one, stored by the server.
const UNNAMED: &str = "Untitled";

// A server whose gateway is the stub, so a run calls it instead of the internet.
fn served(dir: &Path, url: &str) -> Server {
    Server::spawn_with(dir, &[("GAFF_MODEL_API", url.to_string())])
}

#[test]
fn the_chat_stands_only_beside_a_named_document() {
    shows("A document holds a room once it has a name, so the chat waits for the name.");

    let dir = temp_dir("no-document-no-chat");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the empty workspace", |screen| {
        screen.contains(text(Message::EmptyList).as_ref())
    });

    let empty = screen(&mut test);

    assert!(
        !empty.contains(text(Message::Chat).as_ref()),
        "the chat stands with no document open:\n{empty}"
    );
    assert!(
        !empty.contains(text(Message::Send).as_ref()),
        "the field to ask stands with no document open:\n{empty}"
    );

    click(&mut test, text(Message::NewDocument).as_ref());
    eventually(&mut test, "the new row", |screen| screen.contains(UNNAMED));
    settle(&mut test);

    let unnamed = screen(&mut test);

    assert!(
        !unnamed.contains(text(Message::Chat).as_ref()),
        "the chat stands beside a document with no name yet:\n{unnamed}"
    );

    test.write_text("Plan");
    test.press_key(Key::Enter);

    eventually(&mut test, "the chat beside the named document", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
    });

    drop(server);
}

#[test]
fn asking_the_agent_writes_a_block_into_the_document() {
    shows("Ask in the chat, and the answer arrives with a marked block in the document.");

    let dir = temp_dir("agent-ask");
    let stub = Stub::spawn("test/stub-model.ts", &[]);
    let server = served(&dir, &stub.url);

    let (base, user) = published(&dir);

    set_up_agent(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });

    // The chat stands beside the document, and its field takes the keyboard on a press.
    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Write the ticket into the document.");
    test.press_key(Key::Enter);

    eventually(&mut test, "the reply in the chat", |screen| {
        screen.contains("I wrote the block.")
    });
    let shown = eventually(&mut test, "the block in the rendered document", |screen| {
        screen.contains("Ticket ABC-1")
    });

    // The block's marker lines stay out of the way, and the room keeps them for the run that
    // finds its block again.
    settle(&mut test);

    assert!(
        !shown.contains("<!-- agent"),
        "a marker line still shows: {shown}"
    );
    assert!(
        test.inner
            .state
            .blocks
            .iter()
            .any(|block| block.region.is_some()),
        "the block lost its region"
    );

    drop(stub);
    drop(server);
}

#[test]
fn the_chat_mark_puts_the_column_away_and_brings_it_back() {
    shows(
        "The chat stands beside a named document until the bar's mark puts it away, and the mark brings it back.",
    );

    let dir = temp_dir("chat-toggle");
    let server = Server::spawn(&dir);

    let (base, user) = published(&dir);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the chat beside the document", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
    });

    press_label(&mut test, text(Message::Chat).as_ref());

    eventually(&mut test, "the chat to stand down", |screen| {
        !screen.contains(text(Message::NoAgentYet).as_ref())
    });

    press_label(&mut test, text(Message::Chat).as_ref());

    eventually(&mut test, "the chat to come back", |screen| {
        screen.contains(text(Message::NoAgentYet).as_ref())
    });

    drop(server);
}

#[test]
fn a_long_question_wraps_inside_the_chat_card() {
    shows("A question longer than the chat is wide wraps in the card instead of running off it.");

    let dir = temp_dir("chat-wrap");
    let stub = Stub::spawn("test/stub-model.ts", &[]);
    let server = served(&dir, &stub.url);

    let (base, user) = published(&dir);

    set_up_agent(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });

    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    let question = "Write the ticket into the document and say what you changed \
        in the paragraph under it, in one line."
        .to_string();
    let resting = support::boxes_by_key(&mut test, "composer");
    let resting = resting.first().map_or(0.0, |rect| rect.3);

    test.write_text(&question);
    test.poll(Duration::from_millis(20), Duration::from_millis(300));
    let grown = support::boxes_by_key(&mut test, "composer");
    let grown = grown.first().map_or(0.0, |rect| rect.3);

    assert!(
        grown > resting + 16.0,
        "the composer grew from {resting} to {grown} for a long question"
    );

    test.press_key(Key::Enter);

    eventually(&mut test, "the question in the chat", |screen| {
        screen.contains("say what you changed")
    });

    let (_, _, height) = box_of(&mut test, &question).expect("the question");

    assert!(
        height > 40.0,
        "the question runs on one line out of the card, {height} tall"
    );

    drop(stub);
    drop(server);
}

#[test]
fn the_chat_says_what_the_agent_is_doing_while_it_works() {
    shows(
        "Ask, and a floating bar at the foot of the document says Thinking... while the agent works, a second ask sends nothing, then the bar clears when the reply lands.",
    );

    let dir = temp_dir("agent-progress");
    let stub = Stub::spawn("test/stub-model.ts", &[("STUB_DELAY", "4000".to_string())]);
    let server = served(&dir, &stub.url);

    let (base, user) = published(&dir);

    set_up_agent(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });

    let title_before = support::boxes_by_key(&mut test, "doc-title");

    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Write the ticket into the document.");
    test.press_key(Key::Enter);

    // The stub holds its answer, so the run stands in its first step the whole while.
    eventually(&mut test, "the thinking step in the bottom bar", |screen| {
        screen.contains("Thinking")
    });
    // The bar floats at the foot of the document while the agent only thinks, and the title
    // stays where it stood rather than being pushed down.
    let bar = support::boxes_by_key(&mut test, "agent-bar");

    assert!(
        !bar.is_empty(),
        "the bottom bar is missing while the agent thinks"
    );
    assert!(
        bar[0].1 > 600.0,
        "the bar stands at {} instead of the foot",
        bar[0].1
    );
    assert_eq!(
        support::boxes_by_key(&mut test, "doc-title"),
        title_before,
        "the title moved when the bar came in"
    );

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);

    test.write_text("Second question.");
    test.press_key(Key::Enter);
    settle(&mut test);

    let held = screen(&mut test);
    assert!(
        held.contains("Second question."),
        "a second ask left the field while the run held the document:\n{held}"
    );

    eventually(&mut test, "the reply in the chat", |screen| {
        screen.contains("I wrote the block.")
    });

    // The bar slides back down after the agent leaves, then the step reads gone from the screen.
    test.poll(Duration::from_millis(20), Duration::from_millis(500));

    let done = screen(&mut test);
    assert!(
        !done.contains("Thinking"),
        "the thinking line stayed after the reply:\n{done}"
    );
    assert!(
        support::boxes_by_key(&mut test, "agent-bar").is_empty(),
        "the bottom bar stayed after the run ended"
    );

    // The wash holds a moment after the step, then fades out; wait long enough to show it.
    test.poll(Duration::from_millis(20), Duration::from_millis(1500));

    drop(stub);
    drop(server);
}

#[test]
fn the_chat_follows_the_newest_line() {
    shows(
        "A room longer than the card keeps its newest line in view, whether a person or the agent wrote it.",
    );

    let dir = temp_dir("chat-follow");
    let stub = Stub::spawn("test/stub-model.ts", &[]);
    let server = served(&dir, &stub.url);

    let (base, user) = published(&dir);

    set_up_agent(&base);

    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    // One question long enough to fill the card several times over.
    let question = "Write the ticket into the document, and say what you changed in the paragraph \
        under it, in one line. "
        .repeat(40);

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);
    test.write_text(&question);
    test.press_key(Key::Enter);

    eventually(&mut test, "the answer in the chat", |screen| {
        screen.contains("I wrote the block.")
    });
    settle(&mut test);

    let card = support::boxes_by_key(&mut test, "chat")
        .first()
        .copied()
        .expect("the chat card");
    let answer = box_of(&mut test, "I wrote the block.").expect("the answer's line");

    assert!(
        answer.1 + answer.2 <= card.1 + card.3,
        "the newest line stands at {} in a card that ends at {}",
        answer.1 + answer.2,
        card.1 + card.3
    );
    assert!(
        answer.1 >= card.1,
        "the newest line stands above the card, at {}",
        answer.1
    );

    drop(stub);
    drop(server);
}
